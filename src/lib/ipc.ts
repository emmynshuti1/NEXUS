import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

import { t } from './i18n'

export interface AppError { code: string; message: string }

export function toError(e: unknown): AppError {
  if (e && typeof e === 'object' && 'message' in e) return { code: String((e as AppError).code ?? 'error'), message: t(String((e as AppError).message)) }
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

/** WAV audio of a text, spoken by a connected service. */
export async function speechAudio(text: string, engine: string, lang: string): Promise<ArrayBuffer> {
  try {
    const r = await invoke<ArrayBuffer | number[] | null>('speech_say', { text, engine, lang })
    return r instanceof ArrayBuffer ? r : new Uint8Array(r ?? []).buffer
  } catch (e) {
    throw toError(e)
  }
}

/** The name of this window. Without it, a page also hears what the core says to the other windows only. Until 1.4.0 the
    order “start listening”, meant for the small window, therefore opened a second microphone in the large one. */
const me = () => (window as unknown as { __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } } }).__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? 'main'
/** Subscribes for the lifetime of an effect. Safe if the effect is torn down before the subscription exists. */
export function on<T>(event: string, handler: (payload: T) => void): () => void {
  let off: UnlistenFn | null = null
  let gone = false
  void listen<T>(event, (e) => { if (!gone) handler(e.payload) }, { target: { kind: 'WebviewWindow', label: me() } }).then((f) => (gone ? f() : (off = f))).catch((e) => console.error(`NEXUS cannot hear “${event}” in this window`, e))
  return () => {
    gone = true
    off?.()
  }
}
