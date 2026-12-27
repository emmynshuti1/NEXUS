import type { CalEvent } from './types'
import { startOfDay } from './format'

/** The day a week begins with where the user lives: 1 is Monday, 7 is Sunday. */
export function weekStart(region = navigator.language): number {
  try {
    const l = new Intl.Locale(region) as Intl.Locale & { getWeekInfo?: () => { firstDay: number }; weekInfo?: { firstDay: number } }
    return (l.getWeekInfo?.() ?? l.weekInfo)?.firstDay ?? 1
  } catch { return 1 }
}
/** Days are counted on the calendar and not in hours, because two days of the year have 23 and 25 of them. */
export const addDays = (ts: number, n: number) => { const d = new Date(ts); return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n).getTime() }
export const weekOf = (ts: number, first: number) => addDays(startOfDay(ts), -((new Date(ts).getDay() - (first % 7) + 7) % 7))
export function monthDays(ts: number, first: number): number[] {
  const d = new Date(ts), start = weekOf(new Date(d.getFullYear(), d.getMonth(), 1).getTime(), first)
  return Array.from({ length: 42 }, (_, i) => addDays(start, i))
}
/** The events that touch a day. */
export const onDay = <E extends Pick<CalEvent, 'start' | 'end'>>(list: E[], day: number) => { const next = addDays(day, 1); return list.filter((e) => e.start < next && (e.end > day || (e.end === e.start && e.start >= day))) }

export interface Placed<E> { event: E; /** Minutes from midnight. */ top: number; height: number; column: number; columns: number }
/** Events at the same time stand side by side. */
export function place<E extends Pick<CalEvent, 'start' | 'end'>>(list: E[], day: number): Placed<E>[] {
  const next = addDays(day, 1), out: Placed<E>[] = []
  let group: Placed<E>[] = [], ends: number[] = [], last = 0
  const close = () => { group.forEach((p) => { p.columns = ends.length }); group = []; ends = [] }
  for (const event of [...list].sort((a, b) => a.start - b.start || b.end - a.end)) {
    const a = Math.max(event.start, day), b = Math.max(Math.min(event.end, next), a + 25 * 60_000)
    if (a >= last) { close(); last = 0 }
    let column = ends.findIndex((e) => e <= a)
    if (column < 0) column = ends.push(b) - 1; else ends[column] = b
    last = Math.max(last, b)
    const clock = new Date(a), top = a === day ? 0 : clock.getHours() * 60 + clock.getMinutes()
    const p = { event, top, height: Math.min((b - a) / 60_000, 1440 - top), column, columns: 1 }
    group.push(p); out.push(p)
  }
  close()
  return out
}
const pad = (n: number) => String(n).padStart(2, '0')
/** For fields of the browser: `2026-01-31` and `2026-01-31T09:30`, in the time of this computer. */
export const dateField = (ts: number) => { const d = new Date(ts); return `${String(d.getFullYear()).padStart(4, '0')}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}` }
export const timeField = (ts: number) => { const d = new Date(ts); return `${dateField(ts)}T${pad(d.getHours())}:${pad(d.getMinutes())}` }
export const fromField = (v: string) => (v.length === 10 ? new Date(`${v}T00:00`).getTime() : new Date(v).getTime())
/** The next full hour. */
export const nextHour = (now = Date.now()) => { const d = new Date(now); return new Date(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours() + 1).getTime() }
/** `FREQ=WEEKLY;UNTIL=20260131T235959Z` without its end, and the end as a day. */
export function splitRule(rule: string): { rhythm: string; until: string } {
  const u = /(?:^|;)UNTIL=(\d{4})(\d{2})(\d{2})/.exec(rule)
  return { rhythm: rule.replace(/(?:^|;)UNTIL=[^;]*/, '').replace(/^;/, ''), until: u ? `${u[1]}-${u[2]}-${u[3]}` : '' }
}
export const joinRule = (rhythm: string, until: string) => (rhythm && until ? `${rhythm};UNTIL=${until.replaceAll('-', '')}` : rhythm)
