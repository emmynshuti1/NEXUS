import { invoke } from '@tauri-apps/api/core'
import { useApp } from '../store/app'
import { call, toError } from './ipc'

/* The microphone in this window. The core decides who may listen, what is speech and when a phrase is over. This file only
   brings the sound, and guarantees that every microphone it has ever opened is closed again. */

export type Kind = 'talk' | 'note' | 'hold' | 'dictate' | 'wake'
/** The answer of the core to a piece of sound. */
interface Heard { open: boolean; speaking: boolean; level: number; idle: number; parts: number[] }
export interface Hooks { /** The microphone is really open now. */ ready?: () => void; sound?: (h: Heard) => void; part?: (n: number) => void; /** It is closed, whoever closed it. */ over?: () => void }
export interface Mic { /** Closes it. With `finish`, the number of the phrase that was being spoken is returned. */ close: (finish?: boolean) => Promise<number | null> }

const RATE = 16000
/** All tracks this window holds. Empty means that this window does not listen. */
const tracks = new Set<MediaStreamTrack>()
export const listening = () => tracks.size > 0

/** Opens the microphone. Null when it was closed again before it was ready. */
export async function openMic(kind: Kind, hooks: Hooks, still: () => boolean): Promise<Mic | null> {
  const id = await call<number>('mic_open', { kind })
  let mine: MediaStreamTrack[] = [], ctx: AudioContext | null = null, tap: AudioWorkletNode | null = null, gone = false
  const release = (tell = true) => {
    if (gone) return
    gone = true
    if (tap) tap.port.onmessage = null
    for (const x of mine) { x.stop(); tracks.delete(x) }
    void ctx?.close().catch(() => {})
    if (tell) hooks.over?.()
  }
  // Whoever finishes a phrase waits for its number and is not told that the microphone has closed.
  const close = async (finish = false) => { release(!finish); return call<number | null>('mic_close', { id, finish }).catch(() => null) }
  try {
    if (!still()) { await close(); return null }
    const { micId } = useApp.getState().settings
    const stream = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: micId ? { ideal: micId } : undefined, echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1 } })
    mine = stream.getTracks()
    mine.forEach((x) => tracks.add(x))
    if (!still()) { await close(); return null }
    ctx = new AudioContext({ sampleRate: RATE })
    await ctx.audioWorklet.addModule('/tap.js')
    if (!still()) { await close(); return null }
    const source = ctx.createMediaStreamSource(stream)
    tap = new AudioWorkletNode(ctx, 'tap')
    let waiting: ArrayBuffer[] = [], busy = false
    const pump = async () => {
      if (busy) return
      busy = true
      while (waiting.length && !gone) {
        const all = new Uint8Array(waiting.reduce((n, b) => n + b.byteLength, 0))
        waiting.reduce((at, b) => { all.set(new Uint8Array(b), at); return at + b.byteLength }, 0)
        waiting = []
        let h: Heard
        try { h = await invoke<Heard>('mic_feed', all, { headers: { mic: String(id) } }) } catch { h = { open: false, speaking: false, level: 0, idle: 0, parts: [] } }
        // Whatever was recognised after the user had closed the microphone is not wanted any more.
        if (gone) break
        h.parts.forEach((p) => hooks.part?.(p))
        if (!h.open) release()
        else hooks.sound?.(h)
      }
      busy = false
    }
    tap.port.onmessage = (e: MessageEvent<ArrayBuffer>) => { waiting.push(e.data); void pump() }
    // The microphone was pulled out or taken away by Windows.
    mine.forEach((x) => { x.onended = () => void close() })
    source.connect(tap)
    hooks.ready?.()
    return { close }
  } catch (e) {
    await close()
    throw e
  }
}
/** The words of a phrase, or nothing when nobody spoke. */
export const words = (part: number): Promise<string> => invoke<string>('mic_words', { part }).catch((e) => { throw toError(e) })
