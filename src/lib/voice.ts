import { useCallback, useEffect } from 'react'
import { create } from 'zustand'
import { useApp } from '../store/app'
import { t } from './i18n'
import { call, sendAudio, toError } from './ipc'
import type { Message, VoiceStatus } from './types'

type Phase = 'idle' | 'listening' | 'working'
interface VoiceState { state: Phase; level: number; missing: boolean; hands: boolean; speaking: boolean }
const store = create<VoiceState>(() => ({ state: 'idle', level: 0, missing: false, hands: false, speaking: false }))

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

interface Mic { stream: MediaStream; ctx: AudioContext; chunks: Float32Array[]; timer: number; close(): void }
let mic: Mic | null = null

async function open(onChunk: (c: Float32Array, level: number) => void): Promise<Mic> {
  const { micId } = useApp.getState().settings
  const stream = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: micId ? { ideal: micId } : undefined, echoCancellation: true, noiseSuppression: true, channelCount: 1 } })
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

async function begin() {
  if (store.getState().state !== 'idle') return
  stopSpeaking()
  stopHandsFree()
  const s = useApp.getState().settings
  if (s.sttEngine === 'local' && !(await call<VoiceStatus>('voice_status')).ready) {
    store.setState({ missing: true })
    useApp.getState().toast(t('Offline speech recognition needs a one-time download. Open Settings, Voice.'))
    return
  }
  store.setState({ state: 'listening', level: 0 })
  try {
    let quiet = 0, heard = false, last = 0
    const m = await open((c, level) => {
      const now = performance.now()
      if (now - last > 60) { last = now; store.setState({ level: Math.min(1, level * 9) }) }
      if (level > 0.018) { heard = true; quiet = 0 } else quiet += c.length / m.ctx.sampleRate
      // In toggle mode a pause after speech ends the recording.
      if (heard && quiet > 1.6 && s.voiceMode === 'toggle') void end()
    })
    if (store.getState().state !== 'listening') return m.close()
    mic = m
    m.timer = window.setTimeout(() => void end(), 120_000)
  } catch (e) {
    store.setState({ state: 'idle', level: 0 })
    micError(e)
  }
}

async function end() {
  const m = mic
  mic = null
  if (!m) return store.setState({ state: 'idle', level: 0 })
  clearTimeout(m.timer)
  m.close()
  store.setState({ state: 'working', level: 0 })
  try {
    const text = await sendAudio(resample(join(m.chunks), m.ctx.sampleRate))
    const { draft, set } = useApp.getState()
    set({ draft: draft ? `${draft.trimEnd()} ${text}` : text })
    document.getElementById('composer')?.focus()
  } catch (e) {
    useApp.getState().toast(toError(e).message, 'error')
  } finally {
    store.setState({ state: 'idle' })
    void syncHandsFree()
  }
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
  const want = s.voiceActivation && visible && store.getState().state === 'idle'
  if (!want) return stopHandsFree()
  if (ear || !(await call<VoiceStatus>('voice_status')).ready || s.sttEngine !== 'local') return
  let talking = false, quiet = 0, busy = false
  try {
    const m = await open((c, level) => {
      if (busy || store.getState().speaking) { m.chunks.length = 0; return }
      if (level > 0.02) { talking = true; quiet = 0 } else quiet += c.length / m.ctx.sampleRate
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
    ear = m
    store.setState({ hands: true })
  } catch (e) {
    micError(e)
  }
}

/** Markdown read aloud should sound like prose. */
export function speakable(md: string): string {
  return md.replace(/```[\s\S]*?```/g, ` ${t('Code is shown on screen.')} `).replace(/`([^`]*)`/g, '$1').replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/^\s*[#>|-]+\s*/gm, '').replace(/[*_~|]/g, ' ').replace(/\s+/g, ' ').trim()
}
export const voices = () => speechSynthesis.getVoices().filter((v) => v.localService)
export function speak(text: string) {
  stopSpeaking()
  const { ttsVoice, ttsRate } = useApp.getState().settings
  const list = voices()
  const v = list.find((x) => x.voiceURI === ttsVoice) ?? list.find((x) => x.lang.startsWith(document.documentElement.lang)) ?? list[0]
  if (!v) return useApp.getState().toast(t('Windows has no speech voice installed.'), 'error')
  // Long utterances are cut off by some voices, so sentences are queued one by one.
  const parts = speakable(text).match(/[^.!?]+[.!?]*\s*/g) ?? []
  parts.forEach((p, i) => {
    const u = new SpeechSynthesisUtterance(p)
    u.voice = v
    u.lang = v.lang
    u.rate = ttsRate
    if (i === parts.length - 1) u.onend = () => store.setState({ speaking: false })
    u.onerror = () => store.setState({ speaking: false })
    speechSynthesis.speak(u)
  })
  store.setState({ speaking: parts.length > 0 })
}
export function stopSpeaking() {
  if (typeof speechSynthesis !== 'undefined') speechSynthesis.cancel()
  store.setState({ speaking: false })
}

export function useVoice() {
  const s = store()
  const start = useCallback(() => begin(), [])
  const stop = useCallback(() => void end(), [])
  return { ...s, start, stop, toggle: () => (store.getState().state === 'listening' ? void end() : void begin()), dismiss: () => store.setState({ missing: false }) }
}
export const toggleVoice = () => (store.getState().state === 'listening' ? void end() : void begin())

/** Mounted once: reads replies aloud when asked to and keeps hands-free listening in step with the settings. */
export function useVoiceServices() {
  const on = useApp((s) => s.settings.voiceActivation)
  const visible = useApp((s) => s.visible)
  const engine = useApp((s) => s.settings.sttEngine)
  useEffect(() => { void syncHandsFree(); return stopHandsFree }, [on, visible, engine])
  useEffect(() => {
    const h = (e: Event) => { const m = (e as CustomEvent<Message>).detail; if (useApp.getState().settings.speakReplies && m.conversationId === useApp.getState().active) speak(m.content) }
    window.addEventListener('nexus-reply', h)
    return () => window.removeEventListener('nexus-reply', h)
  }, [])
}
