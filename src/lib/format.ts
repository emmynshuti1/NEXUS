import { locale, t } from './i18n'

let hour12 = true
export const setHour12 = (v: boolean) => { hour12 = v }

const pad = (n: number) => String(n).padStart(2, '0')

export function clock(d: Date, seconds = true): string {
  const h = d.getHours()
  const tail = seconds ? `:${pad(d.getSeconds())}` : ''
  if (!hour12) return `${pad(h)}:${pad(d.getMinutes())}${tail}`
  return `${pad(h % 12 || 12)}:${pad(d.getMinutes())}${tail} ${h < 12 ? 'AM' : 'PM'}`
}
export const time = (ts: number) => clock(new Date(ts), false)
export const stamp = (ts: number) => { const d = new Date(ts); return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}` }
export const hm = (ts: number) => { const d = new Date(ts); return `${pad(d.getHours())}:${pad(d.getMinutes())}` }
export function longDate(d: Date): string {
  const day = d.toLocaleDateString(locale(), { weekday: 'long' })
  const month = d.toLocaleDateString(locale(), { month: 'long' })
  return `${day}, ${d.getDate()} ${month} ${d.getFullYear()}`
}
export const startOfDay = (ts: number) => new Date(ts).setHours(0, 0, 0, 0)
export function dayLabel(ts: number, now = Date.now()): string {
  const diff = Math.round((startOfDay(now) - startOfDay(ts)) / 86_400_000)
  if (diff === 0) return t('Today')
  if (diff === 1) return t('Yesterday')
  if (diff === -1) return t('Tomorrow')
  const d = new Date(ts)
  return d.toLocaleDateString(locale(), diff > 1 && diff < 7 ? { weekday: 'long' } : { day: 'numeric', month: 'short', year: d.getFullYear() === new Date(now).getFullYear() ? undefined : 'numeric' })
}
export const when = (ts: number, now?: number) => `${dayLabel(ts, now)}, ${time(ts)}`

export function bytes(n: number, digits = 1): string {
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  while (n >= 1024 && i < 4) { n /= 1024; i++ }
  return `${n >= 100 || i === 0 ? Math.round(n) : n.toFixed(digits).replace(/\.0$/, '')} ${u[i]}`
}
/** Download sizes as shops and model pages state them, in decimal units. */
export const size = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1e6))} MB`)
export function rate(n: number): string {
  if (n >= 1024 * 1024 * 0.95) return `${(n / 1048576).toFixed(1)} MB/s`
  return n >= 1024 ? `${Math.round(n / 1024)} KB/s` : `${Math.round(n)} B/s`
}
export const pct = (n: number | null | undefined) => (n == null ? '—' : `${Math.round(n)}%`)
export function duration(s: number): string {
  const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60)
  return d ? `${d}d ${h}h ${m}m` : h ? `${h}h ${m}m` : m ? `${m}m` : `${Math.floor(s)}s`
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
