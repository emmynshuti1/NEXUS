import { useCallback, useEffect } from 'react'
import { create } from 'zustand'
import { useApp } from '../store/app'
import { t } from './i18n'
import { call, on, sendAudio, speechAudio, toError } from './ipc'
import { cue } from './sound'
import type { SpeechOptions, VoiceStatus } from './types'
import { askedHere } from './ipc'
import type { ChatEvent } from '../store/app'

type Phase = 'idle' | 'listening' | 'working'
/** What a spoken conversation is doing. Off means there is none. */
export type Talk = 'off' | 'listening' | 'thinking' | 'speaking'
/** The reply that is written while it is spoken: up to where it is shown, and whether the first sound is still awaited. */
export interface Lead { id: number; shown: number; waiting: boolean }
interface VoiceState { state: Phase; level: number; missing: boolean; hands: boolean; speaking: boolean; talk: Talk; heard: string; /** Replies up to this message belong to earlier questions. */ since: number; lead: Lead | null }
const store = create<VoiceState>(() => ({ state: 'idle', level: 0, missing: false, hands: false, speaking: false, talk: 'off', heard: '', since: 0, lead: null }))
export const useVoiceState = store

export const RATE = 16000

export function resample(input: Float32Array, from: number): Int16Array {
  const n = Math.floor((input.length * RATE) / from)
  const out = new Int16Array(n)
  const k = from / RATE
  for (let i = 0; i < n; i++) {
    // Averaging the covered samples is enough of a low-pass filter for speech.
    const a = Math.floor(i * k), b = Math.min(input.length, Math.max(a + 1, Math.floor((i + 1) * k)))
    let s = 0
    for (let j = a; j < b; j++) s += input[j]
    out[i] = Math.max(-1, Math.min(1, s / (b - a))) * 32767
  }
  return out
}

/** Recognises the wake word at the start of a phrase and returns the rest, or null. */
export function wake(text: string): string | null {
  const m = /^\W*(?:hey|ok|okay|hello|hi|salut|dis)?\W*(?:nexus|next us|nexxus|lexus)\b[\s,.!?:]*(.*)$/is.exec(text)
  return m ? m[1].trim() : null
}

/** Loud enough to be speech. The threshold follows the noise of the room, so a fan does not count as talking. */
export function detector() {
  let floor = 0.006
  return (level: number) => {
    floor = level < floor ? floor * 0.9 + level * 0.1 : Math.min(0.03, floor * 1.0006)
    return level > Math.max(0.013, floor * 2.6)
  }
}

interface Mic { stream: MediaStream; ctx: AudioContext; chunks: Float32Array[]; timer: number; close(): void }
let mic: Mic | null = null

async function open(onChunk: (c: Float32Array, level: number) => void): Promise<Mic> {
  const { micId } = useApp.getState().settings
  const stream = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: micId ? { ideal: micId } : undefined, echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1 } })
  const ctx = new AudioContext()
  await ctx.audioWorklet.addModule('/tap.js')
  const src = ctx.createMediaStreamSource(stream)
  const tap = new AudioWorkletNode(ctx, 'tap')
  const chunks: Float32Array[] = []
  tap.port.onmessage = (e: MessageEvent<Float32Array>) => {
    let s = 0
    for (const v of e.data) s += v * v
    chunks.push(e.data)
    onChunk(e.data, Math.sqrt(s / e.data.length))
  }
  src.connect(tap)
  return { stream, ctx, chunks, timer: 0, close() { tap.port.onmessage = null; stream.getTracks().forEach((x) => x.stop()); void ctx.close() } }
}

const join = (c: Float32Array[]) => {
  const out = new Float32Array(c.reduce((n, x) => n + x.length, 0))
  let o = 0
  for (const x of c) { out.set(x, o); o += x.length }
  return out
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

async function begin(): Promise<boolean> {
  if (store.getState().state !== 'idle') return false
  stopSpeaking()
  stopHandsFree()
  // Taken at once, so that a second press while the microphone opens does not open it twice.
  store.setState({ state: 'listening', level: 0 })
  const s = useApp.getState().settings
  try {
    if (!(await canHear())) {
      ending.by = 'error'
      store.setState({ state: 'idle', missing: true, talk: 'off' })
      useApp.getState().toast(t('Speech recognition needs an online provider with a key, or a one-time offline download. Open Settings, Voice.'))
      return false
    }
    let quiet = 0, heard = false, last = 0, total = 0
    const loud = detector()
    const talking = () => store.getState().talk !== 'off'
    const m = await open((c, level) => {
      const now = performance.now(), sec = c.length / m.ctx.sampleRate
      total += sec
      if (now - last > 60) { last = now; store.setState({ level: Math.min(1, level * 9) }) }
      if (loud(level)) { heard = true; quiet = 0 } else quiet += sec
      // In toggle mode a pause after speech ends the recording. A conversation also ends by itself when nobody speaks.
      if (heard && quiet > (talking() ? 1.3 : 1.6) && (talking() || s.voiceMode === 'toggle')) void end()
      if (!heard && total > 25 && talking()) stopTalk('silence')
    })
    if (store.getState().state !== 'listening') { m.close(); return false }
    mic = m
    m.timer = window.setTimeout(() => void end(), 120_000)
    cue('listen')
    return true
  } catch (e) {
    ending.by = 'error'
    store.setState({ state: 'idle', level: 0, talk: 'off' })
    micError(e)
    return false
  }
}

async function end() {
  const m = mic
  mic = null
  if (!m) return store.setState({ state: 'idle', level: 0 })
  clearTimeout(m.timer)
  m.close()
  store.setState({ state: 'working', level: 0 })
  const talking = store.getState().talk !== 'off'
  // What was said last time is gone at once. The new words follow as soon as they are recognised.
  if (talking) store.setState({ talk: 'thinking', heard: '', since: newest() })
  let text = ''
  try {
    text = await sendAudio(resample(join(m.chunks), m.ctx.sampleRate))
  } catch (e) {
    const err = toError(e)
    if (!(talking && err.code === 'invalid')) { useApp.getState().toast(err.message, 'error'); ending.by = 'error'; store.setState({ talk: 'off' }) }
  } finally {
    store.setState({ state: 'idle' })
  }
  if (talking) {
    if (store.getState().talk === 'off') return
    // Noise without words: keep listening.
    if (!text) return void listenAgain()
    store.setState({ heard: text })
    if (!(await useApp.getState().send(text))) stopTalk('error')
    return
  }
  if (text) {
    const { draft, set, settings, send, go, screen } = useApp.getState()
    const all = draft ? `${draft.trimEnd()} ${text}` : text
    set({ draft: all })
    if (settings.autoSend) { if ((await send(all)) && screen !== 'assistant' && !document.querySelector('.quick-win')) go('assistant') } else document.getElementById('composer')?.focus()
  }
  void syncHandsFree()
}
/** Throws the recording away. */
function drop() {
  const m = mic
  mic = null
  if (m) { clearTimeout(m.timer); m.close() }
  if (store.getState().state === 'listening') store.setState({ state: 'idle', level: 0 })
}

const newest = () => useApp.getState().messages.reduce((n, m) => Math.max(n, m.id), 0)

// ---------- spoken conversation: listen, think, answer aloud, listen again ----------
async function listenAgain() {
  store.setState({ talk: 'listening', heard: '', since: newest() })
  if (!(await begin()) && store.getState().state === 'idle') store.setState({ talk: 'off' })
}
export function startTalk() {
  if (store.getState().talk !== 'off') return stopTalk()
  drop()
  warmVoice()
  void listenAgain()
}
/** How the last spoken conversation ended. The small window closes itself after `user` and stays for a message after `error`. */
export const ending: { by: 'user' | 'silence' | 'error' } = { by: 'user' }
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
  if (!(await useApp.getState().send(text))) stopTalk('error')
}
/** Interrupts the answer and listens at once, or sends what was said. While the microphone still opens there is nothing to send. */
export function interruptTalk() {
  const { talk } = store.getState()
  if (talk === 'speaking') { stopSpeaking(); void listenAgain() } else if (talk === 'listening' && mic) void end()
}
// ---------- dictating into another program: the microphone stays open, and every pause sends a sentence ----------
let dictation: { stop: () => void } | null = null
export const dictating = () => !!dictation
/** `put` receives the recognised words one part after the other. `end` tells why it is over. */
export async function dictate(put: (text: string) => Promise<void>, end: (why: 'user' | 'silence' | 'error') => void) {
  // The last recording may still be on its way.
  for (let i = 0; i < 40 && store.getState().state !== 'idle'; i++) await pause(100)
  if (dictation || store.getState().state !== 'idle') return
  stopSpeaking()
  stopHandsFree()
  store.setState({ state: 'listening', level: 0 })
  let quiet = 0, heard = false, idle = 0, last = 0, over = false, line = Promise.resolve()
  const loud = detector()
  const send = (m: Mic) => {
    const audio = join(m.chunks)
    m.chunks.length = 0
    const spoke = heard
    heard = false
    quiet = 0
    if (!spoke || audio.length < m.ctx.sampleRate * 0.4) return
    // Recognised at the same time, written in the order in which it was said.
    const text = sendAudio(resample(audio, m.ctx.sampleRate)).catch((e) => { const err = toError(e); if (err.code !== 'invalid') useApp.getState().toast(err.message, 'error'); return '' })
    line = line.then(async () => { const x = await text; if (x) await put(x) }).catch((e) => useApp.getState().fail(e))
  }
  const stop = (why: 'user' | 'silence' | 'error') => {
    if (over) return
    over = true
    dictation = null
    if (mic) { send(mic); clearTimeout(mic.timer); mic.close(); mic = null }
    store.setState({ state: 'working', level: 0 })
    cue('stop')
    void line.finally(() => { store.setState({ state: 'idle' }); end(why); void syncHandsFree() })
  }
  dictation = { stop: () => stop('user') }
  try {
    if (!(await canHear())) { useApp.getState().toast(t('Speech recognition needs an online provider with a key, or a one-time offline download. Open Settings, Voice.')); return stop('error') }
    const m = await open((c, level) => {
      const now = performance.now(), sec = c.length / m.ctx.sampleRate
      if (now - last > 60) { last = now; store.setState({ level: Math.min(1, level * 9) }) }
      if (loud(level)) { heard = true; quiet = 0; idle = 0 } else { quiet += sec; idle += sec }
      if (heard && (quiet > 0.9 || m.chunks.length * 128 > m.ctx.sampleRate * 45)) send(m)
      // Before the first word only a short lead-in is kept.
      if (!heard) { const keep = Math.ceil((m.ctx.sampleRate * 0.5) / 128); if (m.chunks.length > keep) m.chunks.splice(0, m.chunks.length - keep) }
      if (idle > 20) stop('silence')
    })
    if (over) return m.close()
    mic = m
    cue('listen')
  } catch (e) {
    micError(e)
    stop('error')
  }
}
export const endDictation = () => dictation?.stop()

// Hands-free: only while the setting is on, always with a visible indicator, always recognised on this computer.
let ear: Mic | null = null
export function stopHandsFree() {
  ear?.close()
  ear = null
  store.setState({ hands: false })
}
export async function syncHandsFree() {
  const { settings: s, visible } = useApp.getState()
  const want = s.voiceActivation && visible && store.getState().state === 'idle' && store.getState().talk === 'off'
  if (!want) return stopHandsFree()
  // The continuous microphone never uses an online engine, whatever is chosen for ordinary recordings.
  if (ear || s.sttEngine !== 'local' || !(await call<VoiceStatus>('voice_status')).ready) return
  let talking = false, quiet = 0, busy = false
  const loud = detector()
  try {
    const m = await open((c, level) => {
      if (busy || store.getState().speaking) { m.chunks.length = 0; return }
      if (loud(level)) { talking = true; quiet = 0 } else quiet += c.length / m.ctx.sampleRate
      // Silence is discarded continuously. At most half a second is kept as the lead-in of a phrase.
      if (!talking) { const keep = Math.ceil((m.ctx.sampleRate * 0.5) / 128); if (m.chunks.length > keep) m.chunks.splice(0, m.chunks.length - keep); return }
      if (quiet > 0.9 || m.chunks.length * 128 > m.ctx.sampleRate * 15) {
        const audio = join(m.chunks)
        m.chunks.length = 0
        talking = false
        if (audio.length < m.ctx.sampleRate * 0.9) return
        busy = true
        sendAudio(resample(audio, m.ctx.sampleRate))
          .then((x) => { const cmd = wake(x); if (cmd) void useApp.getState().send(cmd); else if (cmd === '') void begin() })
          .catch(() => {})
          .finally(() => { busy = false })
      }
    })
    if (ear) return m.close()
    ear = m
    store.setState({ hands: true })
  } catch (e) {
    micError(e)
  }
}

// ---------- speech output ----------

/** Markdown read aloud should sound like prose. */
export function speakable(md: string): string {
  return md.replace(/```[\s\S]*?```/g, ` ${t('Code is shown on screen.')} `).replace(/`([^`]*)`/g, '$1').replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/https?:\/\/\S+/g, ' ')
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
let turn = 0
let player: HTMLAudioElement | null = null
let release: (() => void) | null = null
let natural = false
/** What has been told already, so that nobody hears the same remark after every sentence. */
const told = new Set<string>()
const once = (key: string, text: string, tone: 'info' | 'error' = 'info') => { if (told.has(key)) return; told.add(key); useApp.getState().toast(text, tone) }
const pause = (ms: number) => new Promise<void>((ok) => setTimeout(ok, ms))
const languageName = (l: string) => { try { return new Intl.DisplayNames([document.documentElement.lang || 'en'], { type: 'language' }).of(l) ?? l } catch { return l } }

/** Makes the online voice ready, so that its first word comes at once. */
let warmed = 0
export function warmVoice() {
  if (Date.now() - warmed < 60_000 || useApp.getState().settings.ttsEngine === 'windows') return
  warmed = Date.now()
  void call<Speaker[]>('speech_order').then((o) => { if (o.slice(0, 2).some((x) => x.id === 'natural')) return call('natural_voices') }).catch(() => {})
}

/** A text that may still be growing while it is spoken. */
interface Source { raw: string; done: boolean; /** Called when more of the text has arrived. */ more: () => void }
interface Hooks { start?: () => void; shown?: (to: number) => void }
const source = (raw: string, done: boolean): Source => ({ raw, done, more: () => {} })
export interface Speaker { id: string; name: string }

/** The language of the last question. An answer usually has the same one. */
function hintOf(): string {
  const q = useApp.getState().messages.findLast((m) => m.role === 'user')?.content ?? '', page = document.documentElement.lang || 'en'
  return q ? detectLanguage(q, page).lang : page
}
/** Speaks a source part by part and resolves when the voice has finished or was stopped.
    The voices are tried in the order of the core: online voices first, the ones of Windows only when nothing else is left. */
async function run(src: Source, mine: number, hooks: Hooks = {}, known?: string) {
  const order = await call<Speaker[]>('speech_order').catch(() => [{ id: 'windows', name: 'Windows' }])
  if (mine !== turn) return
  let who = 0, at = 0, started = false
  // Until the text itself is clear, the words of the user tell which language is meant.
  let tongue = known ?? hintOf()
  const service = () => { const x = order[who]?.id; return x && x !== 'natural' && x !== 'windows' ? x : null }
  interface Part { end: number; text: string; engine: string | null; wav: Promise<ArrayBuffer> | null }
  const next = async (from: number): Promise<Part | null> => {
    for (;;) {
      if (mine !== turn) return null
      const p = segment(src.raw, from, src.done)
      // Rules and empty rows have nothing to say. They are shown together with what follows.
      if (p) { const engine = service(), wav = engine && p.text ? speechAudio(p.text, engine) : null; wav?.catch(() => {}); return { ...p, engine, wav } }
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
    const from = at, progress = (k: number) => hooks.shown?.(wordEnd(src.raw, from + (p.end - from) * k, p.end))
    let spoken = !p.text
    if (p.text && !known) {
      const own = detectLanguage(p.text, tongue), whole = own.sure ? own : detectLanguage(src.raw.slice(0, 1500), tongue)
      tongue = whole.lang
    }
    while (!spoken && who < order.length) {
      const engine = order[who].id
      try {
        if (engine === 'natural') await naturally(p.text, tongue, begin, progress)
        else if (engine === 'windows') await offline(p.text, tongue, mine, begin, progress)
        else {
          // A part that was asked for from an earlier voice is asked for again.
          const wav = await Promise.race([p.engine === engine && p.wav ? p.wav : speechAudio(p.text, engine), pause(started ? 20_000 : 9_000).then(() => { throw { code: 'timeout', message: '' } })])
          if (mine !== turn) return
          if (!wav.byteLength) throw { code: 'empty', message: '' }
          ahead()
          await play(wav, useApp.getState().settings.ttsRate, begin, progress)
        }
        spoken = true
      } catch (e) {
        if (mine !== turn) return
        const limit = toError(e).code === 'rate_limited' || toError(e).code === 'billing', last = order[who], then = order[++who]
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

/** Reads a finished text aloud. */
export async function speak(text: string, lang?: string): Promise<void> {
  stopSpeaking()
  const mine = ++turn
  if (!speakable(text)) return
  store.setState({ speaking: true })
  try { await run(source(text, true), mine, {}, lang) } finally { if (mine === turn) store.setState({ speaking: false }) }
}

/** Reads a text aloud and reports how far the voice has come. */
export async function speakPart(text: string, shown: (at: number) => void): Promise<void> {
  stopSpeaking()
  const mine = ++turn
  if (!speakable(text)) return
  store.setState({ speaking: true })
  try { await run(source(text, true), mine, { start: () => shown(0), shown: (to) => { if (mine === turn) shown(to) } }) } finally { if (mine === turn) store.setState({ speaking: false }) }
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
    if (mine === turn) {
      current = null
      store.setState({ speaking: false, lead: null })
      if (store.getState().talk === 'speaking' || store.getState().talk === 'thinking') void listenAgain()
    }
  }
}
/** Follows the messages of the core. Only the window in which the question was asked speaks the answer. */
export function onChat(e: ChatEvent) {
  const { settings } = useApp.getState(), talking = store.getState().talk !== 'off'
  if (e.type === 'start') {
    const mine = askedHere()
    if (!mine) return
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
function naturally(text: string, lang: string, begin: () => void, progress: (k: number) => void): Promise<void> {
  return new Promise((ok, bad) => {
    natural = true
    const off = on<{ k: string; i: number; n: number }>('voice', (x) => { if (x.k === 'start') begin(); if (x.k === 'at') { begin(); progress(Math.min(1, (x.i + (x.n || 6)) / text.length)) } })
    const done = (f: () => void) => () => { off(); natural = false; if (release === stop) release = null; f() }
    const stop = done(ok)
    release = stop
    call('natural_say', { text, lang }).then(done(ok), (e) => done(() => bad(e))())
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
  if (natural) void call('natural_hush').catch(() => {})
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
  const start = useCallback(() => void begin(), [])
  const stop = useCallback(() => void end(), [])
  return { ...s, start, stop, toggle: toggleVoice, dismiss: () => store.setState({ missing: false }) }
}
export const toggleVoice = () => (store.getState().talk !== 'off' ? stopTalk() : store.getState().state === 'listening' ? void end() : void begin())

/** Mounted once: reads replies aloud when asked to and keeps hands-free listening in step with the settings. */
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
    // Both windows hear this request. The one in front answers it.
    const off = on<string>('speak', (text) => { if (document.visibilityState === 'visible' && (document.hasFocus() || !document.querySelector('.quick-win'))) void speak(text) })
    // Esc pressed twice anywhere, or a conversation that begins in the small window.
    const halt = on('halt', () => { stopTalk(); stopSpeaking() }), elsewhere = on('talk-elsewhere', () => stopTalk())
    return () => { window.removeEventListener('nexus-chat', h); off(); halt(); elsewhere() }
  }, [])
}
