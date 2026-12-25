import { useCallback, useEffect } from 'react'
import { create } from 'zustand'
import { useApp } from '../store/app'
import { t } from './i18n'
import { askedHere, call, on, speechAudio, toError } from './ipc'
import { openMic, words, type Kind, type Mic } from './mic'
import { cue } from './sound'
import type { SpeechOptions, VoicePack, VoiceStatus } from './types'
import type { ChatEvent } from '../store/app'

/** Opening is not listening: nothing on the screen claims that NEXUS hears before it really does. */
type Phase = 'idle' | 'opening' | 'listening' | 'working'
/** What a spoken conversation is doing. Off means there is none. */
export type Talk = 'off' | 'listening' | 'thinking' | 'speaking'
/** The reply that is written while it is spoken: up to where it is shown, and whether the first sound is still awaited. */
export interface Lead { id: number; shown: number; waiting: boolean }
/** Who has the one microphone of the program. */
export interface MicOwner { id: number; window: string; kind: Kind }
interface VoiceState { state: Phase; level: number; /** Somebody is speaking right now. */ voice: boolean; missing: boolean; hands: boolean; mic: MicOwner | null; speaking: boolean; talk: Talk; heard: string; /** Replies up to this message belong to earlier questions. */ since: number; lead: Lead | null }
const store = create<VoiceState>(() => ({ state: 'idle', level: 0, voice: false, missing: false, hands: false, mic: null, speaking: false, talk: 'off', heard: '', since: 0, lead: null }))
export const useVoiceState = store
/** Which window this is. */
export const HERE = (typeof location === 'undefined' ? null : new URLSearchParams(location.search).get('view')) ?? 'main'

/** Recognises the wake word at the start of a phrase and returns the rest, or null. */
export function wake(text: string): string | null {
  const m = /^\W*(?:hey|ok|okay|hello|hi|salut|dis)?\W*(?:nexus|next us|nexxus|lexus)\b[\s,.!?:]*(.*)$/is.exec(text)
  return m ? m[1].trim() : null
}

function micError(e: unknown) {
  const n = (e as DOMException)?.name
  const { toast, fail } = useApp.getState()
  if (n === 'NotAllowedError') toast(t('Microphone access is blocked. Allow it in Windows Settings, Privacy and security, Microphone.'), 'error')
  else if (n === 'NotFoundError') toast(t('No microphone was found.'), 'error')
  else fail(e)
}

/** Whether something can turn speech into text right now: a connected provider, or the offline engine. */
async function canHear(): Promise<boolean> {
  const { sttEngine } = useApp.getState().settings
  if (sttEngine !== 'local') {
    if (sttEngine !== 'auto') return true
    if ((await call<SpeechOptions>('speech_options')).hears) return true
  }
  return (await call<VoiceStatus>('voice_status')).ready
}

// ---------- listening: one phrase at a time ----------
/** Every start and every stop of listening counts one further. Whoever still carries an older number has nothing to say. */
let gen = 0
let mic: Mic | null = null
/** Ends the phrase now, as if a pause had followed. */
let finish: (() => void) | null = null
type Why = 'words' | 'silence' | 'user' | 'error'

/** Closes the microphone of this window and throws away what it heard. Works in every moment, also while it still opens. */
function drop() {
  gen++
  const m = mic
  mic = null
  finish = null
  void m?.close()
  if (store.getState().state !== 'idle') store.setState({ state: 'idle', level: 0, voice: false })
}

/** Waits for one phrase. `limit` is how long nobody may speak, in milliseconds. */
function phrase(kind: Kind, limit: number, first: boolean, still: () => boolean): Promise<number | Why> {
  return new Promise((ok) => {
    let last = 0
    openMic(kind, {
      ready: () => { store.setState({ state: 'listening', level: 0, voice: false }); if (first) cue('listen') },
      sound: (h) => {
        if (!still()) return
        const now = performance.now()
        if (now - last > 90 || h.speaking !== store.getState().voice) { last = now; store.setState({ level: Math.min(1, h.level * 9), voice: h.speaking }) }
        if (limit && !h.speaking && h.idle > limit) { ok('silence'); void mic?.close() }
      },
      part: ok,
      over: () => ok('user'),
    }, still).then((m) => {
      if (!m) return ok('user')
      mic = m
      finish = () => { finish = null; const end = m.close(true); void end.then((n) => ok(n ?? 'user')) }
    }, (e) => { if (still()) micError(e); ok('error') })
  })
}
/** Listens until somebody has said something. Null when somebody else took over or the user closed the microphone. */
async function hear(kind: Kind, limit: number): Promise<{ text: string; why: Why } | null> {
  drop()
  stopHandsFree()
  stopSpeaking()
  const mine = gen, still = () => mine === gen, talking = kind === 'talk'
  store.setState({ state: 'opening', level: 0, voice: false })
  const end = (r: { text: string; why: Why }) => { if (!still()) return null; mic = null; finish = null; store.setState({ state: 'idle', level: 0, voice: false }); return r }
  try {
    if (!(await canHear())) {
      if (!still()) return null
      store.setState({ missing: true })
      useApp.getState().toast(t('Speech recognition needs an online provider with a key, or a one-time offline download. Open Settings, Voice.'))
      return end({ text: '', why: 'error' })
    }
    // A cough or a door is not an answer. After a few of them the microphone is closed all the same.
    for (let noises = 0; noises < 4; noises++) {
      if (!still()) return null
      const got = await phrase(kind, limit, !noises, still)
      if (!still()) return null
      mic = null
      finish = null
      if (typeof got !== 'number') return end({ text: '', why: got })
      store.setState({ state: 'working', level: 0, voice: false, ...(talking ? { talk: 'thinking' as const } : {}) })
      const text = await words(got)
      if (!still()) return null
      if (text) return end({ text, why: 'words' })
      if (kind === 'hold') break
      store.setState({ state: 'opening', ...(talking ? { talk: 'listening' as const } : {}) })
    }
    return end({ text: '', why: 'silence' })
  } catch (e) {
    if (still()) useApp.getState().toast(toError(e).message, 'error')
    return end({ text: '', why: 'error' })
  }
}

/** Spoken words for the message field. */
async function note(hold = false) {
  const h = await hear(hold ? 'hold' : 'note', hold ? 0 : 12_000)
  if (!h) return
  if (h.text) {
    const { draft, set, settings, send, go, screen } = useApp.getState()
    const all = draft ? `${draft.trimEnd()} ${h.text}` : h.text
    set({ draft: all })
    if (settings.autoSend) { if ((await send(all)) && screen !== 'assistant' && HERE === 'main') go('assistant') } else document.getElementById('composer')?.focus()
  } else if (h.why === 'silence') useApp.getState().toast(t('Nobody spoke, so the microphone is closed again.'))
  void syncHandsFree()
}
/** The button was pressed a second time, or let go. */
function endNote() {
  if (finish) finish()
  else if (store.getState().state === 'opening') { drop(); void syncHandsFree() }
}

/** Settings: shows whether this microphone hears the user, and which words arrive. */
export async function tryMic(): Promise<{ text: string; why: Why } | null> { const r = await hear('note', 10_000); void syncHandsFree(); return r }
export const endTry = endNote

const newest = () => useApp.getState().messages.reduce((n, m) => Math.max(n, m.id), 0)

// ---------- spoken conversation: listen, think, answer aloud, listen again ----------
async function listenAgain() {
  store.setState({ talk: 'listening', heard: '', since: newest() })
  const h = await hear('talk', 15_000)
  if (!h || store.getState().talk === 'off') return
  if (!h.text) return stopTalk(h.why === 'words' ? 'silence' : h.why === 'user' ? 'pause' : h.why)
  // What was said last time is gone at once. The answer that follows belongs to these words.
  store.setState({ talk: 'thinking', heard: h.text, since: newest() })
  if (!(await useApp.getState().send(h.text, true)) && store.getState().talk === 'thinking') stopTalk('error')
}
export function startTalk() {
  if (store.getState().talk !== 'off') return stopTalk()
  warmVoice()
  void listenAgain()
}
/** How the last spoken conversation ended. The small window closes itself after `user` and stays after `pause` and `error`. */
export const ending: { by: 'user' | 'pause' | 'silence' | 'error' } = { by: 'user' }
export function stopTalk(by: typeof ending.by = 'user') {
  if (store.getState().talk === 'off') return
  ending.by = by
  store.setState({ talk: 'off' })
  drop()
  stopSpeaking()
  cue('stop')
  void syncHandsFree()
}
/** A question typed during a spoken conversation. It is answered aloud like the others. */
export async function typeTalk(text: string) {
  drop()
  stopSpeaking()
  store.setState({ talk: 'thinking', heard: text, since: newest() })
  if (!(await useApp.getState().send(text, true)) && store.getState().talk === 'thinking') stopTalk('error')
}
/** The round button: interrupts the answer and listens, sends what was said, or closes the microphone when nobody speaks. */
export function interruptTalk() {
  const { talk, voice } = store.getState()
  if (talk === 'speaking') { stopSpeaking(); void listenAgain() } else if (talk === 'listening') { if (voice && finish) finish(); else stopTalk('pause') }
}

// ---------- dictating into another program: the microphone stays open, and every pause sends a sentence ----------
let dictation: { stop: (why: 'user' | 'silence' | 'error') => void; cancel: () => void } | null = null
export const dictating = () => !!dictation
/** `put` receives the recognised words one part after the other. `end` tells why it is over. */
export async function dictate(put: (text: string) => Promise<void>, end: (why: 'user' | 'silence' | 'error') => void) {
  if (dictation) return
  drop()
  stopHandsFree()
  stopSpeaking()
  const mine = gen, still = () => mine === gen
  let over = false, unwanted = false, m: Mic | null = null, line = Promise.resolve(), last = 0
  // Recognised at the same time, written in the order in which it was said.
  const write = (n: number) => {
    const text = words(n).catch((e) => { if (!unwanted) useApp.getState().toast(toError(e).message, 'error'); return '' })
    line = line.then(async () => { const x = await text; if (x && !unwanted) await put(x) }).catch((e) => useApp.getState().fail(e))
  }
  const me = {
    stop: (why: 'user' | 'silence' | 'error') => {
      if (over) return
      over = true
      dictation = null
      const rest = m ? m.close(true) : Promise.resolve(null)
      if (still()) { drop(); store.setState({ state: 'working' }) }
      const now = gen
      cue('stop')
      void rest.then((n) => { if (n != null) write(n); return line }).then(() => line).finally(() => { if (gen === now) store.setState({ state: 'idle' }); end(why); void syncHandsFree() })
    },
    // The window was closed: nothing more is written into the other program.
    cancel: () => { unwanted = true; if (over) return; over = true; dictation = null; if (still()) drop(); else void m?.close(); void syncHandsFree() },
  }
  // From the first moment on it can be ended, also while the microphone still opens.
  dictation = me
  store.setState({ state: 'opening', level: 0, voice: false })
  try {
    if (!(await canHear())) { if (!over) useApp.getState().toast(t('Speech recognition needs an online provider with a key, or a one-time offline download. Open Settings, Voice.')); return me.stop('error') }
    if (over) return
    m = await openMic('dictate', {
      ready: () => { store.setState({ state: 'listening' }); cue('listen') },
      sound: (h) => {
        if (over) return
        const now = performance.now()
        if (now - last > 90 || h.speaking !== store.getState().voice) { last = now; store.setState({ level: Math.min(1, h.level * 9), voice: h.speaking }) }
        if (!h.speaking && h.idle > 20_000) me.stop('silence')
      },
      part: write,
      over: () => { if (!over) me.stop('user') },
    }, () => still() && !over)
    if (m) mic = over ? null : m
  } catch (e) {
    if (!over) micError(e)
    me.stop('error')
  }
}
export const endDictation = () => dictation?.stop('user')
export const cancelDictation = () => dictation?.cancel()

// ---------- hands-free: only while the setting is on, always with a visible sign, always recognised on this computer ----------
let ear: Mic | null = null, earGen = 0, earOpening = false
export function stopHandsFree() {
  earGen++
  earOpening = false
  const e = ear
  ear = null
  void e?.close()
  if (store.getState().hands) store.setState({ hands: false })
}
/** Only the main window listens for the name. Two windows would hear it twice. */
export async function syncHandsFree() {
  const wanted = () => { const { settings: s, visible } = useApp.getState(), v = store.getState(); return HERE === 'main' && s.voiceActivation && s.sttEngine === 'local' && visible && v.state === 'idle' && v.talk === 'off' && (!v.mic || v.mic.kind === 'wake') }
  if (!wanted()) { if (ear || earOpening) stopHandsFree(); return }
  if (ear || earOpening) return
  const mine = ++earGen, still = () => mine === earGen
  earOpening = true
  try {
    // The continuous microphone never uses an online engine, whatever is chosen for ordinary recordings.
    if (!(await call<VoiceStatus>('voice_status')).ready || !still() || !wanted()) return
    const m = await openMic('wake', {
      ready: () => store.setState({ hands: true }),
      part: (n) => void words(n).then((x) => { if (!still()) return; const cmd = wake(x); if (cmd) void useApp.getState().send(cmd); else if (cmd === '') void note() }).catch(() => {}),
      over: () => { if (still()) { ear = null; store.setState({ hands: false }) } },
    }, still)
    if (still()) ear = m
    else void m?.close()
  } catch (e) {
    if (still() && toError(e).code !== 'busy') micError(e)
  } finally {
    if (still()) earOpening = false
  }
}

// ---------- speech output ----------

/** Markdown read aloud should sound like prose. */
export function speakable(md: string): string {
  return md.replace(/^\[(?:Page|Slide|Sheet|File) [^\]\n]*\]$/gm, ' ').replace(/```[\s\S]*?```/g, ` ${t('Code is shown on screen.')} `).replace(/`([^`]*)`/g, '$1').replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/https?:\/\/\S+/g, ' ')
    .replace(/^\s*\|?[\s:|-]+\|?\s*$/gm, '').replace(/^\s*[#>|-]+\s*/gm, '').replace(/[*_~|]/g, ' ').replace(/\s+/g, ' ').trim()
}
/** The next part of a text to be spoken, cut where a sentence, a line or a code block ends. Null while the text that has
    arrived so far does not contain a complete part. The first part is short, so that the voice starts early. */
export function segment(raw: string, from: number, done: boolean, first = from === 0): { end: number; text: string } | null {
  const rest = raw.slice(from)
  if (!rest.trim()) return null
  const max = first ? 220 : 900, enough = first ? 12 : 1
  const code = /^\s*(`{3,}|~{3,})/.exec(rest)
  if (code) {
    const close = rest.indexOf(`\n${code[1]}`, code[0].length)
    if (close < 0) return done ? { end: raw.length, text: speakable(rest) || t('Code is shown on screen.') } : null
    const line = rest.indexOf('\n', close + 1)
    if (line < 0 && !done) return null
    const end = line < 0 ? rest.length : line + 1
    return { end: from + end, text: speakable(rest.slice(0, end)) }
  }
  const fence = rest.search(/\n\s*(?:`{3}|~{3})/)
  const whole = fence >= 0 || done, region = fence >= 0 ? rest.slice(0, fence + 1) : rest
  let best = 0
  for (const m of region.matchAll(/[.!?…]["”»)*_]*(?=\s)|[。！？؟।]|\n/g)) {
    const end = m.index + m[0].length
    // "2." at the start of a line is the number of a list item, not a sentence.
    if (m[0] !== '\n' && /(?:^|\n)\s*\d+\.$/.test(region.slice(0, end))) continue
    const n = speakable(region.slice(0, end)).length
    if (best && n > max) break
    if (n >= enough) { best = end; if (first) break }
  }
  if (!best) {
    if (!whole) return null
    best = region.length
  } else if (whole && !first && speakable(region).length <= max) best = region.length
  // A sentence longer than the limit is cut between two words.
  if (best > max * 1.4) { const at = region.lastIndexOf(' ', max); best = at > 50 ? at + 1 : Math.round(max) }
  return { end: from + best, text: speakable(region.slice(0, best)) }
}
const SCRIPTS: [RegExp, string][] = [[/[\u3040-\u30ff]/g, 'ja'], [/[\uac00-\ud7af]/g, 'ko'], [/[\u4e00-\u9fff]/g, 'zh'], [/[\u0600-\u06ff]/g, 'ar'], [/[\u0400-\u04ff]/g, 'ru'], [/[\u0900-\u097f]/g, 'hi'], [/[\u0590-\u05ff]/g, 'he'], [/[\u0370-\u03ff]/g, 'el'], [/[\u0e00-\u0e7f]/g, 'th'], [/[\u1200-\u137f]/g, 'am'], [/[\u0980-\u09ff]/g, 'bn'], [/[\u0b80-\u0bff]/g, 'ta'], [/[\u10a0-\u10ff]/g, 'ka']]
const COMMON: Record<string, string> = {
  en: 'the and is of to you that with for are this it have can what how your was will not be on my we do if here hello hi yes thanks please sure',
  fr: 'le la les des est et une que vous dans pour pas je tu nous il elle ce cette sur avec qui du au aux mais plus tout très bien suis êtes sont peux puis votre mon ma ça oui non bonjour salut merci comment aujourd hui voici alors',
  es: 'el los las es una que por para con del como está yo tú usted su mi pero más muy bien soy eres son puedo hola gracias sí qué cómo hoy aquí ayudar buenos días',
  de: 'der die das und ist nicht ein eine mit für auf sie den ich du wir es zu im von wie was kann bin sind haben hallo danke ja nein heute gern bitte guten',
  pt: 'os uma não que para com você está mais como em do da eu ele ela seu minha mas muito bem sou são posso olá obrigado sim hoje aqui ajudar bom dia',
  it: 'il che di una per non sono con della come è gli io tu lei mi ti ma più molto bene posso ciao grazie sì oggi qui aiutare buongiorno questo',
  nl: 'de het een en is niet van voor met ik je jij wij dat die op te zijn kan hallo dank ja nee vandaag hoe wat graag goedemorgen',
  sw: 'na ya wa kwa ni katika hii kama cha za au kuwa mimi wewe yako habari jambo asante ndiyo hapana leo nini vipi sana karibu rafiki naweza kusaidia',
  rw: 'ni mu ku na kandi cyangwa ko muri iki uyu kuri ubu muraho mwaramutse murakoze yego oya amakuru neza cyane wowe njye nshobora gufasha uyu munsi',
  tr: 've bir bu için ile değil ben sen siz çok ne nasıl evet hayır merhaba teşekkürler bugün var daha gibi olarak',
  pl: 'i w nie jest się na to że z do jak ja ty co czy tak dzień dobry cześć dziękuję dzisiaj mogę jestem bardzo',
  id: 'dan yang di ini itu untuk dengan tidak saya anda kamu ada apa bagaimana ya halo terima kasih hari bisa akan dari',
  vi: 'và là của có không cho tôi bạn này được với một những xin chào cảm ơn hôm nay gì như thế nào',
  sv: 'och att det är en som på för med inte jag du vi har kan hej tack ja nej idag hur vad mycket',
  ro: 'și este nu un o în la cu pe eu tu că mai foarte bună mulțumesc da astăzi cum ce pentru sunt pot',
}
const LISTS = Object.entries(COMMON).map(([l, x]) => [l, new Set(x.split(' '))] as const)
/** Letters that only some of these languages use. */
const MARKS: [RegExp, string[]][] = [[/[œçêëîïûùàè]/g, ['fr']], [/[ñ¿¡]/g, ['es']], [/[ßäö]/g, ['de', 'sv']], [/[ãõ]/g, ['pt']], [/[łżźśćę]/g, ['pl']], [/[ğış]/g, ['tr']], [/[ăơưđạảấầậắằặẹẻếềểệịọốồộớờợụủứừựỳỷỹ]/g, ['vi']], [/[șț]/g, ['ro']], [/å/g, ['sv']]]
/** The language of a text and how sure that is. The wrong language ruins every voice, so short texts lean on `hint`. */
export function detectLanguage(text: string, hint: string): { lang: string; sure: boolean } {
  const letters = (text.match(/\p{L}/gu) ?? []).length
  for (const [re, l] of SCRIPTS) { const n = (text.match(re) ?? []).length; if (n > 1 && n > letters * 0.25) return { lang: l === 'ru' && /[іїєґ]/i.test(text) ? 'uk' : l === 'ar' && /[پچگٹڈ]/.test(text) ? (/[ٹڈں]/.test(text) ? 'ur' : 'fa') : l, sure: true } }
  const low = text.toLowerCase(), words = low.split(/[^\p{L}]+/u).filter(Boolean).slice(0, 300)
  const score = LISTS.map(([l, set]) => {
    let n = words.filter((w) => set.has(w)).length + (l === hint ? 0.6 : 0)
    for (const [re, of] of MARKS) if (of.includes(l)) n += Math.min(4, (low.match(re) ?? []).length) * 0.7
    return [l, n] as const
  }).sort((a, b) => b[1] - a[1])
  const [best, second] = score
  if (best[1] < 1) return { lang: hint, sure: false }
  return { lang: best[0], sure: best[1] >= 2 && best[1] >= second[1] * 1.35 }
}
export const guessLanguage = (text: string, fallback: string): string => detectLanguage(text, fallback).lang

export const voices = () => (typeof speechSynthesis === 'undefined' ? [] : speechSynthesis.getVoices().filter((v) => v.localService))
/** A Windows voice that speaks this language, first the chosen one. A voice never reads a language it does not know. */
export function windowsVoice<V extends { voiceURI: string; lang: string }>(list: V[], lang: string, chosen: string): V | undefined {
  const near: Record<string, string> = { rw: 'sw', rn: 'sw', no: 'nb' }
  const can = (v: V) => { const l = v.lang.toLowerCase().split(/[-_]/)[0]; return l === lang || l === near[lang] }
  return list.find((x) => x.voiceURI === chosen && can(x)) ?? list.find(can)
}
/** Counts what is said in this window. Whoever carries an older number stays silent. */
let turn = 0
/** The permission of the core to speak. There is one voice in the whole program, whatever window it comes from. */
let mouth = 0
let player: HTMLAudioElement | null = null
let release: (() => void) | null = null
async function claim(mine: number): Promise<boolean> {
  const id = await call<number | null>('mouth_take').catch(() => null)
  if (!id) return false
  if (mine !== turn) { void call('mouth_done', { id }).catch(() => {}); return false }
  mouth = id
  return true
}
/** What has been told already, so that nobody hears the same remark after every sentence. */
const told = new Set<string>()
const once = (key: string, text: string, tone: 'info' | 'error' = 'info') => { if (told.has(key)) return; told.add(key); useApp.getState().toast(text, tone) }
const pause = (ms: number) => new Promise<void>((ok) => setTimeout(ok, ms))
const languageName = (l: string) => { try { return new Intl.DisplayNames([document.documentElement.lang || 'en'], { type: 'language' }).of(l) ?? l } catch { return l } }

/** Voices that can be downloaded for this computer. `alone` means that no online voice speaks the language. */
const voicePacks = () => call<VoicePack[]>('voice_packs').then((x) => x ?? []).catch((): VoicePack[] => [])

/** Makes the online voice ready, so that its first word comes at once. */
let warmed = 0
export function warmVoice() {
  if (Date.now() - warmed < 60_000 || useApp.getState().settings.ttsEngine === 'windows') return
  warmed = Date.now()
  void call<Speaker[]>('speech_order').then((o) => { if (o.slice(0, 2).some((x) => x.id === 'natural')) return call('natural_voices') }).catch(() => {})
}

/** A text that may still be growing while it is spoken. */
interface Source { raw: string; done: boolean; /** What an action wants to have said before the answer goes on. */ first: string[]; /** Called when more of the text has arrived. */ more: () => void }
interface Hooks { start?: () => void; shown?: (to: number) => void }
const source = (raw: string, done: boolean): Source => ({ raw, done, first: [], more: () => {} })
export interface Speaker { id: string; name: string }

/** The language of the last question. An answer usually has the same one. */
function hintOf(): string {
  const q = useApp.getState().messages.findLast((m) => m.role === 'user')?.content ?? '', page = document.documentElement.lang || 'en'
  return q ? detectLanguage(q, page).lang : page
}
/** Speaks a source part by part and resolves when the voice has finished or was stopped.
    The voices are tried in the order of the core: online voices first, the ones of Windows only when nothing else is left. */
async function run(src: Source, mine: number, hooks: Hooks = {}, known?: string, only?: string) {
  const [all, packs] = await Promise.all([call<Speaker[]>('speech_order').catch(() => [{ id: 'windows', name: 'Windows' }]), voicePacks()])
  if (mine !== turn) return
  const order = only ? [{ id: only, name: only }] : all
  // While the user speaks to NEXUS in another window, the text is only shown.
  if (!(await claim(mine))) return
  /** What was said already. An answer that repeats what an action has just said is not read a second time. */
  const said: string[] = []
  const plain = (x: string) => x.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim()
  let who = 0, at = 0, started = false
  // Until the text itself is clear, the words of the user tell which language is meant.
  let tongue = known ?? hintOf()
  const service = () => { const x = order[who]?.id; return x && x !== 'natural' && x !== 'windows' && x !== 'here' ? x : null }
  interface Part { end: number; text: string; extra?: boolean; engine: string | null; wav: Promise<ArrayBuffer> | null }
  const next = async (from: number): Promise<Part | null> => {
    for (;;) {
      if (mine !== turn) return null
      const extra = src.first.shift()
      if (extra) return { end: from, text: extra, extra: true, engine: null, wav: null }
      const p = segment(src.raw, from, src.done)
      // Rules and empty rows have nothing to say. They are shown together with what follows.
      if (p) { const engine = service(), wav = engine && p.text ? speechAudio(p.text, engine, tongue) : null; wav?.catch(() => {}); return { ...p, engine, wav } }
      if (src.done) return null
      await new Promise<void>((ok) => { src.more = ok; setTimeout(ok, 500) })
    }
  }
  let coming = next(0)
  for (;;) {
    const p = await coming
    if (!p || mine !== turn) break
    // The next part is prepared while this one plays, so there is no gap between them.
    let asked = false
    const ahead = () => { if (!asked) { asked = true; coming = next(p.end) } }
    const begin = () => { if (!started) { started = true; hooks.start?.() } }
    const from = at, progress = (k: number) => { if (!p.extra) hooks.shown?.(wordEnd(src.raw, from + (p.end - from) * k, p.end)) }
    const key = plain(p.text)
    let spoken = !p.text || (!p.extra && key.length > 12 && said.some((x) => x.includes(key)))
    if (p.extra) said.push(key)
    if (p.text && !known) {
      const own = detectLanguage(p.text, tongue), whole = own.sure ? own : detectLanguage(src.raw.slice(0, 1500), tongue)
      tongue = whole.lang
    }
    // This part alone may need another voice, because not every voice knows its language.
    for (let k = who; !spoken && k < order.length;) {
      const { id: engine } = order[k]
      try {
        // A language without an online voice of its own is read by the one that was downloaded for it.
        const own = engine === 'natural' ? packs.find((x) => x.lang === tongue && x.alone) : undefined
        if (own && !own.ready) once(`pack-${tongue}`, t('There is a voice made for {language}. You can download it in Settings, Voice.', { language: languageName(tongue) }))
        if (engine === 'natural' && !own?.ready) await naturally(p.text, tongue, begin, progress)
        else if (engine === 'windows') await offline(p.text, tongue, mine, begin, progress)
        else {
          const by = own?.ready ? 'here' : engine
          // A part that was asked for from an earlier voice is asked for again.
          const wav = await Promise.race([p.engine === by && p.wav ? p.wav : speechAudio(p.text, by, tongue), pause(by === 'here' ? 60_000 : started ? 20_000 : 9_000).then(() => { throw { code: 'timeout', message: '' } })])
          if (mine !== turn) return
          if (!wav.byteLength) throw { code: 'empty', message: '' }
          ahead()
          await play(wav, useApp.getState().settings.ttsRate, begin, progress)
        }
        spoken = true
      } catch (e) {
        if (mine !== turn) return
        const { code } = toError(e), limit = code === 'rate_limited' || code === 'billing', last = order[k], then = order[++k]
        // Another language is no reason to give up a voice for the rest of the answer.
        if (code === 'voice_missing') continue
        if (code === 'timeout' && last.id !== 'here') void call('speech_slow', { engine: last.id }).catch(() => {})
        who = k
        if (then?.id === 'windows') once('windows', t('No online voice can be reached at the moment. A voice of Windows speaks until one is back.'))
        else if (limit && then) once(`limit-${last.id}`, t('The voice of {a} has reached the limit of your key for today. The voice of {b} speaks instead.', { a: last.name, b: then.name }))
      }
    }
    if (mine !== turn) return
    ahead()
    begin()
    at = p.end
    hooks.shown?.(at)
  }
}
/** Never shows half a word. */
export function wordEnd(raw: string, at: number, max: number): number {
  const i = Math.round(at)
  if (i >= max) return max
  const m = /\s/.exec(raw.slice(i, max))
  return m ? i + m.index : max
}

/** The end of a text that nobody interrupted. */
function finished(mine: number): boolean {
  if (mine !== turn) return false
  const id = mouth
  mouth = 0
  if (id) void call('mouth_done', { id }).catch(() => {})
  store.setState({ speaking: false })
  return true
}
/** Reads a finished text aloud. */
export async function speak(text: string, lang?: string, only?: string): Promise<void> {
  stopSpeaking()
  const mine = ++turn
  if (!speakable(text)) return
  store.setState({ speaking: true })
  try { await run(source(text, true), mine, {}, lang, only) } finally { finished(mine) }
}
/** What an action wants to have said. While an answer is read aloud it takes its turn there, so that there are never two voices. */
export function sayAlso(text: string) {
  if (!current) return void speak(text)
  current.src.first.push(text)
  current.src.more()
}

/** Reads a text aloud and reports how far the voice has come. */
export async function speakPart(text: string, shown: (at: number) => void): Promise<void> {
  stopSpeaking()
  const mine = ++turn
  if (!speakable(text)) return
  store.setState({ speaking: true })
  try { await run(source(text, true), mine, { start: () => shown(0), shown: (to) => { if (mine === turn) shown(to) } }) } finally { finished(mine) }
}

// ---------- replies: the voice leads, the text is written along with it ----------
let current: { id: number; src: Source } | null = null
async function follow(id: number, src: Source) {
  stopSpeaking()
  const mine = ++turn, talking = () => store.getState().talk !== 'off'
  current = { id, src }
  const write = useApp.getState().settings.writeWithVoice || talking()
  store.setState({ speaking: true, lead: write ? { id, shown: 0, waiting: true } : null })
  try {
    await run(src, mine, {
      start: () => { const { lead, talk } = store.getState(); store.setState({ ...(lead ? { lead: { ...lead, waiting: false } } : {}), ...(talk === 'thinking' ? { talk: 'speaking' as const } : {}) }) },
      shown: (to) => { const { lead } = store.getState(); if (lead?.id === id && to > lead.shown) store.setState({ lead: { ...lead, shown: to } }) },
    })
  } finally {
    if (finished(mine)) {
      current = null
      store.setState({ lead: null })
      if (store.getState().talk === 'speaking' || store.getState().talk === 'thinking') void listenAgain()
    }
  }
}
/** Follows the messages of the core. Only the window in which the question was asked speaks the answer. */
let own = 0
export function onChat(e: ChatEvent) {
  const { settings } = useApp.getState(), talking = store.getState().talk !== 'off'
  // The tone for a finished reply belongs to the window in which the question was asked, and never sounds into a voice.
  if (e.type === 'done' && e.message.id === own && e.message.status === 'ok' && !talking && !settings.speakReplies && !store.getState().speaking) cue('reply')
  if (e.type === 'start') {
    const mine = askedHere()
    if (!mine) return
    own = e.assistant.id
    if (talking || settings.speakReplies) warmVoice()
    if (e.assistant.status === 'streaming') { if (talking || settings.speakReplies) void follow(e.assistant.id, source('', false)) }
    // Answers that need no model, such as the system status, arrive complete.
    else if (talking) void follow(e.assistant.id, source(e.assistant.content, true))
    return
  }
  if (!current) return
  if (e.type === 'delta' && e.id === current.id) { current.src.raw += e.text; current.src.more() }
  // Another model begins this reply again, so the voice does as well.
  if (e.type === 'reset' && e.id === current.id) { if (current.src.raw) void follow(e.id, source('', false)); return }
  if (e.type === 'done' && e.message.id === current.id) {
    if (e.message.status !== 'ok') { if (talking) stopTalk(e.message.status === 'cancelled' ? 'user' : 'error'); else stopSpeaking(); return }
    current.src.raw = e.message.content
    current.src.done = true
    current.src.more()
  }
}

function play(wav: ArrayBuffer, rate: number, begin: () => void, progress: (k: number) => void): Promise<void> {
  return new Promise((ok, bad) => {
    const url = URL.createObjectURL(new Blob([wav], { type: 'audio/wav' }))
    const a = new Audio(url)
    a.preservesPitch = true
    a.playbackRate = rate
    // The text runs a moment ahead of the voice, like subtitles do.
    const tick = setInterval(() => { if (a.duration > 0) progress(Math.min(1, (a.currentTime + 0.25) / a.duration)) }, 60)
    const done = (f: () => void) => () => { clearInterval(tick); URL.revokeObjectURL(url); if (player === a) { player = null; release = null } f() }
    player = a
    release = done(ok)
    a.onended = done(ok)
    a.onerror = done(() => bad({ code: 'audio', message: t('The audio could not be played.') }))
    void Promise.resolve(a.play()).then(begin).catch(done(() => bad({ code: 'audio', message: t('The audio could not be played.') })))
  })
}
/** One of the natural online voices. The core reports each word, so the text can be written along exactly. */
let parts = 0
function naturally(text: string, lang: string, begin: () => void, progress: (k: number) => void): Promise<void> {
  return new Promise((ok, bad) => {
    const part = ++parts
    const off = on<{ part: number; k: string; i: number; n: number }>('voice', (x) => { if (x.part !== part) return; if (x.k === 'start') begin(); if (x.k === 'at') { begin(); progress(Math.min(1, (x.i + (x.n || 6)) / text.length)) } })
    const done = (f: () => void) => () => { off(); if (release === stop) release = null; f() }
    const stop = done(ok)
    release = stop
    call('natural_say', { turn: mouth, part, text, lang }).then(done(ok), (e) => done(() => bad(e))())
  })
}
function offline(text: string, lang: string, mine: number, begin: () => void, progress: (k: number) => void): Promise<void> {
  const { ttsVoice, ttsRate } = useApp.getState().settings
  const v = windowsVoice(voices(), lang, ttsVoice)
  if (!v) {
    begin()
    if (!voices().length) once('none', t('Windows has no speech voice installed.'), 'error')
    else once(`lang-${lang}`, t('No voice on this computer speaks {language}. With an internet connection NEXUS reads it aloud.', { language: languageName(lang) }))
    return Promise.resolve()
  }
  // Long utterances are cut off by some voices, so sentences are queued one by one.
  const parts = text.match(/[^.!?。！？؟]+[.!?。！？؟]*\s*/g) ?? []
  return new Promise((ok) => {
    release = ok
    let before = 0
    parts.forEach((p, i) => {
      const u = new SpeechSynthesisUtterance(p), start = before
      before += p.length
      u.voice = v
      u.lang = v.lang
      u.rate = ttsRate
      u.onstart = () => { if (mine === turn) begin() }
      u.onboundary = (e) => { if (mine === turn) progress(Math.min(1, (start + e.charIndex + (e.charLength || 6)) / text.length)) }
      u.onend = () => { if (mine !== turn) return; progress(Math.min(1, (start + p.length) / text.length)); if (i === parts.length - 1) ok() }
      u.onerror = () => { if (mine === turn) { begin(); ok() } }
      speechSynthesis.speak(u)
    })
    if (!parts.length) ok()
  })
}
export function stopSpeaking() {
  turn++
  const id = mouth
  mouth = 0
  if (id) void call('mouth_done', { id }).catch(() => {})
  if (typeof speechSynthesis !== 'undefined') speechSynthesis.cancel()
  player?.pause()
  release?.()
  player = null
  release = null
  current?.src.more()
  current = null
  // Whatever was still waiting for the voice is shown at once.
  if (store.getState().speaking || store.getState().lead) store.setState({ speaking: false, lead: null })
}

export function useVoice() {
  const s = store()
  const start = useCallback(() => void note(true), [])
  return { ...s, start, stop: endNote, toggle: toggleVoice, dismiss: () => store.setState({ missing: false }) }
}
export const toggleVoice = () => { const { talk, state } = store.getState(); if (talk !== 'off') stopTalk(); else if (state === 'listening' || state === 'opening') endNote(); else if (state === 'idle') void note() }

/** Mounted once in each window: reads replies aloud when asked to, and follows what the core says about microphone and voice. */
export function useVoiceServices() {
  const active = useApp((s) => s.settings.voiceActivation)
  const visible = useApp((s) => s.visible)
  const engine = useApp((s) => s.settings.sttEngine)
  const out = useApp((s) => s.settings.ttsEngine)
  useEffect(() => { void syncHandsFree(); return stopHandsFree }, [active, visible, engine])
  useEffect(() => { told.clear(); warmed = 0 }, [out])
  useEffect(() => {
    const h = (e: Event) => onChat((e as CustomEvent<ChatEvent>).detail)
    window.addEventListener('nexus-chat', h)
    const offs = [
      // The core has chosen this window.
      on<string>('speak', sayAlso),
      // Another window has begun to speak.
      on<number>('mouth', (id) => { if (mouth && id !== mouth) stopSpeaking() }),
      on<MicOwner | null>('mic', (mic) => {
        store.setState({ mic })
        if (mic && mic.kind !== 'wake' && mic.window !== HERE) { stopTalk(); cancelDictation(); if (store.getState().state !== 'idle') drop(); stopHandsFree() }
        if (!mic) void syncHandsFree()
      }),
      // This window was hidden or closed. Nothing of it goes on in secret.
      on('left', () => { stopTalk(); cancelDictation(); if (store.getState().state !== 'idle') drop(); if (HERE !== 'main') stopSpeaking() }),
      // Esc pressed twice anywhere.
      on('halt', () => { stopTalk(); cancelDictation(); if (store.getState().state !== 'idle') drop(); stopSpeaking() }),
    ]
    return () => { window.removeEventListener('nexus-chat', h); offs.forEach((f) => f()) }
  }, [])
}
