import { useApp } from '../store/app'
import { CARDS, useCards } from './cards'
import { useFit } from './fit'
import { t } from './i18n'
import type { Screen } from './types'

/* Where the user has put cards and sidebars. Nothing stored means the design decides, exactly as before. */

/** Place and size as parts of the area of the screen, so that it fits a window of any size. */
export interface Spot { x: number; y: number; w: number; h: number }
export interface Size { w?: number; h?: number }
export interface Layout {
  /** Cards in rows, from top to bottom. A side column has rows of one card. */ rows?: Partial<Record<Screen, string[][]>>
  /** Cards that lie freely above the others, the last one on top. */ floats?: Record<string, Spot>
  /** Side columns on the left. */ flip?: Partial<Record<Screen, boolean>>
  /** Widths and heights the user has given to cards, in pixels of that moment. They count as shares, so every window size works. */ sizes?: Record<string, Size>
  /** Width of a side column, as a part of the screen. */ side?: Partial<Record<Screen, number>>
  /** The sidebar: on the right, or lying freely, and its width. */ bar?: { right?: boolean; w?: number; free?: Spot }
}
export const DEFAULT_ROWS: Partial<Record<Screen, string[][]>> = {
  dashboard: [['hero', 'feed'], ['cpu', 'memory', 'storage', 'battery', 'timeline'], ['monitor', 'quick', 'recent'], ['reminders', 'notes', 'healthCard']],
  system: [['gauges', 'live'], ['history', 'info', 'hardware'], ['logs', 'quickS'], ['programs', 'drives']],
  assistant: [['core'], ['stats'], ['actionsA'], ['saved']],
  activity: [['feedL'], ['logsL'], ['actionsL'], ['kinds']],
}
/** Screens whose cards stand in one column beside the main part. */
export const COLUMN: Screen[] = ['assistant', 'activity']

const num = (v: unknown, lo: number, hi: number, or: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : or)
const spot = (v: unknown): Spot | null => { if (!v || typeof v !== 'object') return null; const s = v as Spot; return { x: num(s.x, 0, 1, 0), y: num(s.y, 0, 1, 0), w: num(s.w, 0.05, 1, 0.3), h: num(s.h, 0.05, 1, 0.3) } }
/** Reads what is stored. Anything unknown, double or damaged is left out, so that no card can get lost. */
export function parse(raw: unknown): Layout {
  if (!raw || typeof raw !== 'object') return {}
  const l = raw as Layout, out: Layout = {}
  const floats = Object.entries(l.floats ?? {}).flatMap(([id, s]) => { const p = CARDS[id] && spot(s); return p ? [[id, p] as const] : [] })
  if (floats.length) out.floats = Object.fromEntries(floats)
  for (const screen of Object.keys(DEFAULT_ROWS) as Screen[]) {
    const have = l.rows?.[screen]
    if (!Array.isArray(have)) continue
    const known = DEFAULT_ROWS[screen]!, all = known.flat(), seen = new Set<string>()
    const rows = have.map((r) => (Array.isArray(r) ? r.filter((id) => all.includes(id) && !seen.has(id) && seen.add(id)) : [])).filter((r) => r.length)
    // Cards of a later version come where the design has them.
    known.forEach((r, i) => { const rest = r.filter((id) => !seen.has(id)); if (rest.length) rows.splice(Math.min(i, rows.length), 0, rest) })
    out.rows = { ...out.rows, [screen]: rows }
  }
  const sizes = Object.entries(l.sizes ?? {}).flatMap(([id, s]) => { const w = num(s?.w, 60, 6000, 0), h = num(s?.h, 60, 6000, 0); return CARDS[id] && (w || h) ? [[id, { ...(w ? { w } : {}), ...(h ? { h } : {}) }] as const] : [] })
  if (sizes.length) out.sizes = Object.fromEntries(sizes)
  const side = COLUMN.flatMap((s) => { const v = num(l.side?.[s], 0.15, 0.6, 0); return v ? [[s, v] as const] : [] })
  if (side.length) out.side = Object.fromEntries(side)
  const flip = Object.fromEntries(COLUMN.filter((s) => l.flip?.[s] === true).map((s) => [s, true]))
  if (Object.keys(flip).length) out.flip = flip
  if (l.bar && typeof l.bar === 'object') { const free = spot(l.bar.free); out.bar = { ...(l.bar.right === true ? { right: true } : {}), ...(typeof l.bar.w === 'number' ? { w: num(l.bar.w, 210, 460, 300) } : {}), ...(free ? { free } : {}) } }
  return out
}

const without = (rows: string[][], id: string) => rows.map((r) => r.filter((x) => x !== id)).filter((r) => r.length)
export type Drop =
  | { kind: 'swap'; with: string } | { kind: 'beside'; of: string; after: boolean } | { kind: 'row'; of: string; after: boolean }
  | { kind: 'free'; spot: Spot } | { kind: 'home' }
/** The layout after a card was dropped. Pure, so it can be tested. */
export function drop(l: Layout, screen: Screen, id: string, to: Drop): Layout {
  const rows = l.rows?.[screen] ?? DEFAULT_ROWS[screen]!
  const floats = { ...l.floats }
  delete floats[id]
  const put = (r: string[][]): Layout => ({ ...l, floats, rows: { ...l.rows, [screen]: r } })
  switch (to.kind) {
    // Its place in the rows is kept, so that it can be put back.
    case 'free': return { ...l, floats: { ...floats, [id]: to.spot } }
    case 'home': return { ...l, floats }
    case 'swap': return to.with === id ? l : put(rows.map((r) => r.map((x) => (x === id ? to.with : x === to.with ? id : x))))
    case 'beside': {
      if (to.of === id) return l
      if (COLUMN.includes(screen)) return drop(l, screen, id, { ...to, kind: 'row' })
      return put(without(rows, id).map((r) => { const i = r.indexOf(to.of); return i < 0 ? r : [...r.slice(0, i + +to.after), id, ...r.slice(i + +to.after)] }))
    }
    case 'row': {
      if (to.of === id && rows.some((r) => r.length === 1 && r[0] === id)) return put(rows)
      const at = rows.find((r) => r.includes(to.of))!.filter((x) => x !== id), rest = without(rows, id)
      const i = at.length ? rest.findIndex((r) => r.includes(at[0])) : rows.findIndex((r) => r.includes(id))
      return put([...rest.slice(0, i + +to.after), [id], ...rest.slice(i + +to.after)])
    }
  }
}
/** Rows without cards that are hidden or lie freely. */
export const docked = (l: Layout, screen: Screen, off: (id: string) => boolean): string[][] => (l.rows?.[screen] ?? DEFAULT_ROWS[screen] ?? []).map((r) => r.filter((id) => !off(id) && !l.floats?.[id])).filter((r) => r.length)

/** What a card needs to show its content without cutting words. */
const NEED: Record<string, number> = { hero: 430, feed: 290, cpu: 165, memory: 165, storage: 165, battery: 165, timeline: 340, monitor: 420, quick: 330, recent: 290, reminders: 270, notes: 270, healthCard: 270, gauges: 700, live: 440, history: 400, info: 310, hardware: 300, logs: 400, quickS: 470, programs: 310, drives: 310 }
export const needOf = (id: string) => NEED[id] ?? 280
/** Shares of the cards of a row. Cards without a size of their own keep the proportion the design gives them. */
export function widths(ids: string[], design: Record<string, number>, sizes: Layout['sizes'] = {}): number[] {
  const own = ids.filter((x) => sizes[x]?.w), k = own.length ? own.reduce((n, x) => n + sizes[x].w! / (design[x] ?? 440), 0) / own.length : 1
  return ids.map((x) => Math.round((sizes[x]?.w ?? (design[x] ?? 440) * k) * 10) / 10)
}
/** Heights of rows for the grid: `least` is what the content needs, `share` the proportion of the design. Rows that are together
    taller than the screen keep their height, and the screen scrolls. */
export function heights(rows: string[][], design: { least: number; share: number }[], sizes: Layout['sizes'] = {}, room = 0): string {
  const mine = rows.map((r) => r.map((x) => sizes[x]?.h).find(Boolean)), own = mine.filter(Boolean).length
  const k = own ? mine.reduce<number>((n, h, i) => n + (h ? h / design[i].share : 0), 0) / own : 1
  const share = rows.map((_, i) => mine[i] ?? design[i].share * k), over = own > 0 && room > 0 && share.reduce((a, b) => a + b, 0) > room + 4
  return rows.map((_, i) => `minmax(${Math.round(over ? Math.max(design[i].least, share[i]) : design[i].least)}px, ${Math.round(share[i] * 10) / 10}fr)`).join(' ')
}
/** The edges of a box within reach of the pointer. */
export function edges(b: { left: number; top: number; right: number; bottom: number }, x: number, y: number, reach = 7): { l: boolean; r: boolean; t: boolean; b: boolean } | null {
  if (x < b.left - reach || x > b.right + reach || y < b.top - reach || y > b.bottom + reach) return null
  const e = { l: Math.abs(x - b.left) <= reach, r: Math.abs(x - b.right) <= reach, t: Math.abs(y - b.top) <= reach, b: Math.abs(y - b.bottom) <= reach }
  return e.l || e.r || e.t || e.b ? e : null
}
/** A box after some of its edges were moved, never smaller than `min` and never outside of the area. */
export function stretch(s: { x: number; y: number; w: number; h: number }, e: { l: boolean; r: boolean; t: boolean; b: boolean }, dx: number, dy: number, W: number, H: number, min = { w: 210, h: 130 }) {
  let { x, y, w, h } = s
  if (e.l) { const to = Math.max(0, Math.min(x + w - min.w, x + dx)); w += x - to; x = to } else if (e.r) w = Math.max(min.w, Math.min(W - x, w + dx))
  if (e.t) { const to = Math.max(0, Math.min(y + h - min.h, y + dy)); h += y - to; y = to } else if (e.b) h = Math.max(min.h, Math.min(H - y, h + dy))
  return { x, y, w, h }
}
/** Splits a row that holds more than fits side by side. What the user has arranged stays as it is. */
export function wrap(rows: string[][], width: number, grow: number): string[][] {
  if (!width) return rows
  return rows.flatMap((r) => { const out: string[][] = [[]]; let used = 0; for (const id of r) { const n = (NEED[id] ?? 280) * grow + 14; if (used && used + n > width) { out.push([]); used = 0 } out.at(-1)!.push(id); used += n } return out })
}

/** Where a pointer over the docked cards would drop a card. */
export interface Box { id: string; l: number; t: number; r: number; b: number }
export function zone(boxes: Box[], id: string, x: number, y: number, column: boolean): Drop | null {
  const b = boxes.find((b) => x >= b.l - 8 && x <= b.r + 8 && y >= b.t - 8 && y <= b.b + 8)
  if (!b || b.id === id) return null
  const w = b.r - b.l, h = b.b - b.t, edge = Math.min(34, w * 0.18), top = Math.min(26, h * 0.18)
  if (y < b.t + top) return { kind: 'row', of: b.id, after: false }
  if (y > b.b - top) return { kind: 'row', of: b.id, after: true }
  if (!column && x < b.l + edge) return { kind: 'beside', of: b.id, after: false }
  if (!column && x > b.r - edge) return { kind: 'beside', of: b.id, after: true }
  return Math.hypot(x - (b.l + w / 2), y - (b.t + h / 2)) < Math.min(46, w * 0.25, h * 0.32) ? { kind: 'swap', with: b.id } : null
}
/** Keeps a free card inside its area and large enough to be read. */
export function fitSpot(px: { x: number; y: number; w: number; h: number }, W: number, H: number, min = { w: 210, h: 130 }): Spot {
  const w = Math.min(W, Math.max(min.w, px.w)), h = Math.min(H, Math.max(min.h, px.h))
  return { x: Math.min(W - w, Math.max(0, px.x)) / W, y: Math.min(H - h, Math.max(0, px.y)) / H, w: w / W, h: h / H }
}

let noticed = 0
let last: { raw: unknown; parsed: Layout } | null = null
const read = (raw: unknown): Layout => { if (!last || last.raw !== raw) last = { raw, parsed: parse(raw) }; return last.parsed }
export const layoutNow = () => read(useApp.getState().settings.layout)
export const useLayout = () => read(useApp((s) => s.settings.layout))
/** Stores a layout. The first word of a change is a way back. */
export function setLayout(to: Layout, note?: string, before?: unknown) {
  const { settings, save, toast } = useApp.getState(), old = before === undefined ? settings.layout : before
  // Shown at once, stored right after.
  useApp.setState({ settings: { ...settings, layout: to } })
  void save({ layout: to })
  // One notice for moving things, not a pile of them.
  if (note) useApp.setState((s) => ({ toasts: s.toasts.filter((x) => x.id !== noticed) }))
  if (note) toast(note, 'info', { label: t('Undo'), run: () => void save({ layout: old ?? null }) })
  if (note) noticed = useApp.getState().toasts.at(-1)?.id ?? 0
}
export function resetLayout(screen?: Screen) {
  const l = layoutNow()
  if (!screen) return setLayout({}, t('Everything is back in its place.'))
  const mine = (id: string) => CARDS[id]?.screen === screen, rows = { ...l.rows }, flip = { ...l.flip }, side = { ...l.side }
  delete rows[screen]
  delete flip[screen]
  delete side[screen]
  const others = <T,>(of?: Record<string, T>) => Object.fromEntries(Object.entries(of ?? {}).filter(([id]) => !mine(id)))
  setLayout({ ...l, rows, flip, side, floats: others(l.floats), sizes: others(l.sizes) }, t('Everything is back in its place.'))
}
/** What the user sees while an edge is being moved. It is stored when the edge is let go. */
export function previewLayout(to: Layout) { useApp.setState((s) => ({ settings: { ...s.settings, layout: to } })) }
/** Free cards need room. In a narrow window they stand in their rows like the others. */
export const useRoom = () => useFit((f) => !/\bw(?:860|1130)\b/.test(f.classes))
/** The visible cards of a screen: in rows, and lying freely. */
export function useArranged(screen: Screen) {
  const l = useLayout(), get = useCards(), room = useRoom(), used = room ? l : { ...l, floats: undefined }
  const off = (id: string) => get(id) === 'off'
  return {
    rows: docked(used, screen, off),
    free: Object.entries(used.floats ?? {}).filter(([id]) => CARDS[id].screen === screen && !off(id)),
    /** The user has changed the rows, so the special forms of the design no longer fit. */ own: !!l.rows?.[screen] || [...Object.keys(used.floats ?? {}), ...Object.keys(l.sizes ?? {})].some((id) => CARDS[id].screen === screen),
    sizes: l.sizes, side: l.side?.[screen],
    flip: !!l.flip?.[screen],
  }
}
/** Moves with the keyboard, from the menu of a card. */
export function nudge(screen: Screen, id: string, way: 'left' | 'right' | 'up' | 'down', off: (id: string) => boolean): Layout | null {
  const l = layoutNow(), rows = docked(l, screen, off), y = rows.findIndex((r) => r.includes(id))
  if (y < 0) return null
  const x = rows[y].indexOf(id)
  if (way === 'left' || way === 'right') { const n = rows[y][x + (way === 'left' ? -1 : 1)]; return n ? drop(l, screen, id, { kind: 'swap', with: n }) : null }
  const next = rows[y + (way === 'up' ? -1 : 1)]
  if (!next) return rows[y].length > 1 ? drop(l, screen, id, { kind: 'row', of: rows[y].find((c) => c !== id)!, after: way === 'down' }) : null
  return COLUMN.includes(screen) ? drop(l, screen, id, { kind: 'swap', with: next[0] }) : drop(l, screen, id, { kind: 'beside', of: next[Math.min(x, next.length - 1)], after: false })
}
