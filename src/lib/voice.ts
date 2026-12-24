import { useCallback, useEffect } from 'react'
import { create } from 'zustand'
import { useApp } from '../store/app'
import { t } from './i18n'
import { call, on, sendAudio, speechAudio, toError } from './ipc'
import { cue } from './sound'
import type { Message, SpeechOptions, VoiceStatus } from './types'

type Phase = 'idle' | 'listening' | 'working'
/** What a spoken conversation is doing. Off means there is none. */
export type Talk = 'off' | 'listening' | 'thinking' | 'speaking'
interface VoiceState { state: Phase; level: number; missing: boolean; hands: boolean; speaking: boolean; talk: Talk; heard: string }
const store = create<VoiceState>(() => ({ state: 'idle', level: 0, missing: false, hands: false, speaking: false, talk: 'off', heard: '' }))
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
      if (!heard && total > 25 && talking()) stopTalk()
    })
    if (store.getState().state !== 'listening') { m.close(); return false }
    mic = m
    m.timer = window.setTimeout(() => void end(), 120_000)
    cue('listen')
    return true
  } catch (e) {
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
  if (talking) store.setState({ talk: 'thinking' })
  let text = ''
  try {
    text = await sendAudio(resample(join(m.chunks), m.ctx.sampleRate))
  } catch (e) {
    const err = toError(e)
    if (!(talking && err.code === 'invalid')) { useApp.getState().toast(err.message, 'error'); store.setState({ talk: 'off' }) }
  } finally {
    store.setState({ state: 'idle' })
  }
  if (talking) {
    if (store.getState().talk === 'off') return
    // Noise without words: keep listening.
    if (!text) return void listenAgain()
    store.setState({ heard: text })
    if (!(await useApp.getState().send(text))) stopTalk()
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

// ---------- spoken conversation: listen, think, answer aloud, listen again ----------
let rounds = 0
async function listenAgain() {
  store.setState({ talk: 'listening' })
  if (!(await begin()) && store.getState().state === 'idle') store.setState({ talk: 'off' })
}
export function startTalk() {
  if (store.getState().talk !== 'off') return stopTalk()
  drop()
  rounds = 0
  store.setState({ heard: '' })
  void listenAgain()
}
export function stopTalk() {
  if (store.getState().talk === 'off') return
  store.setState({ talk: 'off' })
  drop()
  stopSpeaking()
  cue('stop')
  void syncHandsFree()
}
/** Interrupts the answer and listens at once. */
export function interruptTalk() {
  const { talk } = store.getState()
  if (talk === 'speaking') { stopSpeaking(); void listenAgain() } else if (talk === 'listening') void end()
}
async function answered(m: Message) {
  const app = useApp.getState()
  if (m.conversationId !== app.active) return
  if (store.getState().talk !== 'off') {
    if (m.status !== 'ok') return stopTalk()
    store.setState({ talk: 'speaking' })
    const mine = ++rounds
    await speak(m.content)
    if (mine === rounds && store.getState().talk === 'speaking') void listenAgain()
  } else if (m.status === 'ok' && app.settings.speakReplies) void speak(m.content)
}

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
/** Pieces that end at a sentence. The first is short, so that speaking starts quickly. */
export function pieces(text: string, first = 220, rest = 900): string[] {
  const out: string[] = []
  let cur = ''
  for (const s of text.match(/[^.!?。！？؟।]+[.!?。！？؟।]*\s*/g) ?? (text ? [text] : [])) {
    const max = out.length ? rest : first
    if (cur && cur.length + s.length > max) { out.push(cur.trim()); cur = '' }
    cur += s
    while (cur.length > rest) { const at = cur.lastIndexOf(' ', rest); const n = at > 50 ? at : rest; out.push(cur.slice(0, n).trim()); cur = cur.slice(n) }
  }
  if (cur.trim()) out.push(cur.trim())
  return out
}
/** A guess that is good enough to choose a Windows voice. Online voices recognise the language themselves. */
export function guessLanguage(text: string, fallback: string): string {
  const script: [RegExp, string][] = [[/[\u3040-\u30ff]/, 'ja'], [/[\uac00-\ud7af]/, 'ko'], [/[\u4e00-\u9fff]/, 'zh'], [/[\u0600-\u06ff]/, 'ar'], [/[\u0400-\u04ff]/, 'ru'], [/[\u0900-\u097f]/, 'hi'], [/[\u0590-\u05ff]/, 'he'], [/[\u0370-\u03ff]/, 'el'], [/[\u0e00-\u0e7f]/, 'th'], [/[\u1200-\u137f]/, 'am']]
  for (const [re, l] of script) if (re.test(text)) return l
  const common: Record<string, string> = { en: 'the and is of to you that with for are this it', fr: 'le la les des est et une que vous dans pour pas', es: 'el los las es una que por para con del como está', de: 'der die das und ist nicht ein mit für auf sie den', pt: 'os uma não que para com você está mais como em do', it: 'il che di una per non sono con della come è gli', sw: 'na ya wa kwa ni katika hii kama cha za au kuwa', rw: 'ni mu ku na kandi cyangwa ko muri iki uyu kuri ubu' }
  const words = text.toLowerCase().split(/[^\p{L}]+/u).slice(0, 200)
  let best = fallback, top = 0
  for (const [l, list] of Object.entries(common)) { const set = new Set(list.split(' ')), n = words.filter((w) => set.has(w)).length + (l === fallback ? 0.5 : 0); if (n > top) { top = n; best = l } }
  return best
}

export const voices = () => (typeof speechSynthesis === 'undefined' ? [] : speechSynthesis.getVoices().filter((v) => v.localService))
let turn = 0
let player: HTMLAudioElement | null = null
let release: (() => void) | null = null
let warned = false

/** Speaks and resolves when the voice has finished or was stopped. */
export async function speak(text: string): Promise<void> {
  stopSpeaking()
  const mine = ++turn
  const list = pieces(speakable(text))
  if (!list.length) return
  store.setState({ speaking: true })
  const { settings, toast } = useApp.getState()
  let at = 0
  try {
    if (settings.ttsEngine !== 'windows') {
      try {
        // The next piece is requested while the current one plays, so there is no gap between them.
        let next: Promise<ArrayBuffer> | null = speechAudio(list[0])
        for (; at < list.length && next; at++) {
          const wav: ArrayBuffer = await next
          if (mine !== turn) return
          if (!wav.byteLength) break
          next = at + 1 < list.length ? speechAudio(list[at + 1]) : null
          next?.catch(() => {})
          await play(wav, settings.ttsRate)
          if (mine !== turn) return
        }
        if (at >= list.length) return
      } catch (e) {
        if (mine !== turn) return
        if (!warned) { warned = true; toast(`${toError(e).message} ${t('Using the Windows voice instead.')}`, 'error') }
      }
    }
    if (mine === turn) await offline(list.slice(at).join(' '), mine)
  } finally {
    if (mine === turn) store.setState({ speaking: false })
  }
}
function play(wav: ArrayBuffer, rate: number): Promise<void> {
  return new Promise((ok, bad) => {
    const url = URL.createObjectURL(new Blob([wav], { type: 'audio/wav' }))
    const a = new Audio(url)
    a.preservesPitch = true
    a.playbackRate = rate
    const done = (f: () => void) => () => { URL.revokeObjectURL(url); if (player === a) { player = null; release = null } f() }
    player = a
    release = done(ok)
    a.onended = done(ok)
    a.onerror = done(() => bad({ code: 'audio', message: t('The audio could not be played.') }))
    void a.play().catch(done(() => bad({ code: 'audio', message: t('The audio could not be played.') })))
  })
}
function offline(text: string, mine: number): Promise<void> {
  const { ttsVoice, ttsRate } = useApp.getState().settings
  const list = voices(), lang = guessLanguage(text, document.documentElement.lang)
  const v = list.find((x) => x.voiceURI === ttsVoice) ?? list.find((x) => x.lang.toLowerCase().startsWith(lang)) ?? list.find((x) => x.lang.startsWith(document.documentElement.lang)) ?? list[0]
  if (!v) { useApp.getState().toast(t('Windows has no speech voice installed.'), 'error'); return Promise.resolve() }
  // Long utterances are cut off by some voices, so sentences are queued one by one.
  const parts = text.match(/[^.!?。！？؟]+[.!?。！？؟]*\s*/g) ?? []
  return new Promise((ok) => {
    release = ok
    parts.forEach((p, i) => {
      const u = new SpeechSynthesisUtterance(p)
      u.voice = v
      u.lang = v.lang
      u.rate = ttsRate
      if (i === parts.length - 1) u.onend = () => ok()
      u.onerror = () => { if (mine === turn) ok() }
      speechSynthesis.speak(u)
    })
    if (!parts.length) ok()
  })
}
export function stopSpeaking() {
  turn++
  if (typeof speechSynthesis !== 'undefined') speechSynthesis.cancel()
  player?.pause()
  release?.()
  player = null
  release = null
  if (store.getState().speaking) store.setState({ speaking: false })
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
  useEffect(() => { warned = false }, [out])
  useEffect(() => {
    const h = (e: Event) => void answered((e as CustomEvent<Message>).detail)
    window.addEventListener('nexus-reply', h)
    const off = on<string>('speak', (text) => void speak(text))
    return () => { window.removeEventListener('nexus-reply', h); off() }
  }, [])
}
