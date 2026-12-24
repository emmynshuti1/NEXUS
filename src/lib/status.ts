import { t } from './i18n'
import type { AiStatus } from './types'

export interface Status { ok: boolean; /** Short word for the header. */ word: string; tip: string; /** Word for the model itself, in the assistant. */ ai: string; aiOk: boolean; aiTip: string }

/** One judgement for the whole application, so the header and the assistant can never contradict each other.
    The header speaks about both the network and the model, the assistant only about the model. */
export function statusOf(online: boolean, ai: AiStatus): Status {
  const local = !!ai.local, who = ai.providerName ?? ''
  const state = !online && !local && ai.state !== 'none' && ai.state !== 'blocked' ? 'offline' : ai.state
  const model: Record<AiStatus['state'], [string, boolean, string]> = {
    online: [t('ONLINE'), true, t('The model answered the last request.')],
    unknown: local ? [t('STANDBY'), false, t('The model starts with your next message.')] : [t('READY'), true, t('{name} is set up. It is contacted with your next message.', { name: who })],
    busy: [t('BUSY'), false, t('{name} could not answer a moment ago. This is a problem on its side and usually passes within minutes. NEXUS checks again by itself.', { name: who })],
    offline: local ? [t('OFFLINE'), false, t('The program that runs the local model does not answer.')] : [t('OFFLINE'), false, t('There is no internet connection, and this model is reached over the internet.')],
    blocked: [t('BLOCKED'), false, t('Local-only mode is on, so online models are not used.')],
    none: [t('NO MODEL'), false, t('No AI model has been chosen yet.')],
  }
  const [aiWord, aiOk, aiTip] = model[state]
  // Somebody else answers for the moment. That is worth knowing, but it is not a problem.
  if (ai.standIn && online) {
    const tip = t('{a} cannot answer at the moment, so {b} helps out. NEXUS returns to your choice by itself.', { a: ai.model ?? who, b: ai.standIn.model })
    return { ok: true, word: t('Online'), tip, ai: t('ONLINE'), aiOk: true, aiTip: tip }
  }
  const base = { ai: aiWord, aiOk, aiTip }
  if (!online) return { ...base, ok: false, word: t('Offline'), tip: local ? t('No internet connection. Your local model still works.') : t('No internet connection. Online models cannot answer until it is back.') }
  if (state === 'busy') return { ...base, ok: false, word: t('AI busy'), tip: aiTip }
  if (state === 'offline') return { ...base, ok: false, word: t('AI offline'), tip: t('The internet connection works, but the local model does not answer.') }
  if (state === 'blocked') return { ...base, ok: false, word: t('AI blocked'), tip: aiTip }
  return { ...base, ok: true, word: t('Online'), tip: state === 'none' ? t('The internet connection works. No AI model has been chosen yet.') : t('The internet connection works and the AI model is ready.') }
}
