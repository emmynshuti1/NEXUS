import { language, locale, t } from './i18n'

let hour12 = true
export const setHour12 = (v: boolean) => { hour12 = v }

/** Keeps “09:00 AM” and “2.4 MB/s” in this order inside text that is written from the right. */
const whole = (s: string) => (typeof document !== 'undefined' && document.documentElement.dataset.dir === 'rtl' ? `\u2066${s}\u2069` : s)
const pad = (n: number) => String(n).padStart(2, '0')

export function clock(d: Date, seconds = true): string {
  const h = d.getHours()
  const tail = seconds ? `:${pad(d.getSeconds())}` : ''
  if (!hour12) return `${pad(h)}:${pad(d.getMinutes())}${tail}`
  return whole(`${pad(h % 12 || 12)}:${pad(d.getMinutes())}${tail} ${h < 12 ? 'AM' : 'PM'}`)
}
export const time = (ts: number) => clock(new Date(ts), false)
export const stamp = (ts: number) => { const d = new Date(ts); return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}` }
export const hm = (ts: number) => { const d = new Date(ts); return `${pad(d.getHours())}:${pad(d.getMinutes())}` }
// The browser inside Windows knows no dates in Kinyarwanda, and others write them with the year first.
const RW = {
  weekday: { long: ['Ku cyumweru', 'Kuwa mbere', 'Kuwa kabiri', 'Kuwa gatatu', 'Kuwa kane', 'Kuwa gatanu', 'Kuwa gatandatu'], short: ['cyu.', 'mbe.', 'kab.', 'gtu.', 'kan.', 'gnu.', 'gnd.'] },
  month: { long: ['Mutarama', 'Gashyantare', 'Werurwe', 'Mata', 'Gicurasi', 'Kamena', 'Nyakanga', 'Kanama', 'Nzeri', 'Ukwakira', 'Ugushyingo', 'Ukuboza'], short: ['mut.', 'gas.', 'wer.', 'mat.', 'gic.', 'kam.', 'nya.', 'kan.', 'nze.', 'ukw.', 'ugu.', 'uku.'] },
}
export function dated(at: Date | number, o: Intl.DateTimeFormatOptions): string {
  const d = new Date(at)
  if (language() !== 'rw') return d.toLocaleDateString(locale(), o)
  const name = (k: 'weekday' | 'month', i: number) => RW[k][o[k] === 'long' ? 'long' : 'short'][i]
  return new Intl.DateTimeFormat('en-GB', o).formatToParts(d).map((p) => (p.type === 'weekday' ? name('weekday', d.getDay()) : p.type === 'month' && /\D/.test(p.value) ? name('month', d.getMonth()) : p.value)).join('')
}
export function longDate(d: Date): string {
  // Each language has its own order and its own form of the month beside a day.
  if (!['en-GB', 'fr'].includes(locale())) return dated(d, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })
  const day = dated(d, { weekday: 'long' })
  const month = dated(d, { month: 'long' })
  return `${day}, ${d.getDate()} ${month} ${d.getFullYear()}`
}
export const startOfDay = (ts: number) => new Date(ts).setHours(0, 0, 0, 0)
export function dayLabel(ts: number, now = Date.now()): string {
  const diff = Math.round((startOfDay(now) - startOfDay(ts)) / 86_400_000)
  if (diff === 0) return t('Today')
  if (diff === 1) return t('Yesterday')
  if (diff === -1) return t('Tomorrow')
  const d = new Date(ts)
  return dated(d, diff > 1 && diff < 7 ? { weekday: 'long' } : { day: 'numeric', month: 'short', year: d.getFullYear() === new Date(now).getFullYear() ? undefined : 'numeric' })
}
export const when = (ts: number, now?: number) => `${dayLabel(ts, now)}, ${time(ts)}`

export function bytes(n: number, digits = 1): string {
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  while (n >= 1024 && i < 4) { n /= 1024; i++ }
  return whole(`${n >= 100 || i === 0 ? Math.round(n) : n.toFixed(digits).replace(/\.0$/, '')} ${u[i]}`)
}
/** Download sizes as shops and model pages state them, in decimal units. */
export const size = (n: number) => whole(n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1e6))} MB`)
export function rate(n: number): string {
  if (n >= 1024 * 1024 * 0.95) return whole(`${(n / 1048576).toFixed(1)} MB/s`)
  return whole(n >= 1024 ? `${Math.round(n / 1024)} KB/s` : `${Math.round(n)} B/s`)
}
export const pct = (n: number | null | undefined) => (n == null ? '—' : `${Math.round(n)}%`)
export function duration(s: number): string {
  const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60)
  return whole(d ? `${d}d ${h}h ${m}m` : h ? `${h}h ${m}m` : m ? `${m}m` : `${Math.floor(s)}s`)
}
export const temp = (c: number, unit: 'C' | 'F') => (unit === 'F' ? `${Math.round(c * 1.8 + 32)}°F` : `${Math.round(c)}°C`)
export const tokens = (n: number) => (n >= 1e6 ? `${+(n / 1e6).toFixed(1)}M` : n >= 1000 ? `${Math.round(n / (n % 1024 === 0 ? 1024 : 1000))}K` : String(n))
/** "gemma3:4b" becomes "GEMMA 3 : 4B", as in the header of the assistant. */
export function modelLabel(id: string): string {
  const base = id.split('/').pop() ?? id
  const [n, tag] = base.split(':')
  const name = n.replace(/([a-z])(\d)/gi, '$1 $2').replace(/[-_]+/g, ' ').toUpperCase()
  return tag && tag !== 'latest' ? `${name} : ${tag.toUpperCase()}` : name
}
