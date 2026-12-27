import { tongue } from './i18n'

/** Languages this computer is set to, for the top of the list. */
/** Whether people who write this language count the hours to twelve. */
export const twelve = (code: string) => { if (code === 'en') return true; try { return new Intl.DateTimeFormat(code, { hour: 'numeric' }).resolvedOptions().hour12 ?? false } catch { return false } }
export const near = (wanted: readonly string[] = navigator.languages) => { const c = wanted.map((w) => { const l = w.toLowerCase(); if (/^zh-(tw|hk|mo|hant)/.test(l)) return 'zh-TW'; const b = l.split('-')[0]; return ({ tl: 'fil', nb: 'no', nn: 'no', iw: 'he', in: 'id' } as Record<string, string>)[b] ?? b }); return [...new Set(c)].filter((x) => tongue(x)) }
