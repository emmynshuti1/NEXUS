import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export interface AppError { code: string; message: string }

export function toError(e: unknown): AppError {
  if (e && typeof e === 'object' && 'message' in e) return { code: String((e as AppError).code ?? 'error'), message: String((e as AppError).message) }
  return { code: 'error', message: String(e) }
}

/** Every window hears every chat event. This one speaks only answers to questions that were asked in it. */
let asked = 0
export const askedHere = () => { const yes = Date.now() - asked < 20_000; asked = 0; return yes }

/** Calls a core command. Failures always arrive as { code, message }. */
export async function call<T = void>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (command === 'chat_send' || command === 'chat_regenerate' || command === 'chat_edit') asked = Date.now()
  try {
    return await invoke<T>(command, args)
  } catch (e) {
    throw toError(e)
  }
}

export async function sendAudio(pcm: Int16Array): Promise<string> {
  try {
    return await invoke<string>('voice_transcribe', new Uint8Array(pcm.buffer, pcm.byteOffset, pcm.byteLength))
  } catch (e) {
    throw toError(e)
  }
}

/** WAV audio of a text, spoken by a connected service. */
export async function speechAudio(text: string, engine: string): Promise<ArrayBuffer> {
  try {
    const r = await invoke<ArrayBuffer | number[] | null>('speech_say', { text, engine })
    return r instanceof ArrayBuffer ? r : new Uint8Array(r ?? []).buffer
  } catch (e) {
    throw toError(e)
  }
}

/** Subscribes for the lifetime of an effect. Safe if the effect is torn down before the subscription exists. */
export function on<T>(event: string, handler: (payload: T) => void): () => void {
  let off: UnlistenFn | null = null
  let gone = false
  void listen<T>(event, (e) => { if (!gone) handler(e.payload) }).then((f) => (gone ? f() : (off = f))).catch((e) => console.error(`NEXUS cannot hear “${event}” in this window`, e))
  return () => {
    gone = true
    off?.()
  }
}
