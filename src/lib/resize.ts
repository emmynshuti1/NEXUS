import { useEffect, useRef, useState } from 'react'
import { CARDS } from './cards'
import { useFit } from './fit'
import { t } from './i18n'
import { COLUMN, edges, layoutNow, needOf, previewLayout, setLayout, stretch, type Layout, type Size } from './layout'
import type { Screen } from './types'
import { useApp } from '../store/app'

/* Cards, rows and side columns change their size at their edges, as windows do. The place between two cards belongs to
   both: one grows, the other makes room. */

interface Item { id: string; box: DOMRect }
type Edge =
  | { kind: 'col'; row: Item[]; at: number } | { kind: 'row'; rows: Item[][]; at: number } | { kind: 'side'; area: DOMRect; right: number }
  | { kind: 'free'; id: string; box: DOMRect; area: DOMRect; edges: NonNullable<ReturnType<typeof edges>> }
/** Where the pointer is, and how that place looks. */
export interface Hot { edge: Edge; cursor: 'ew' | 'ns' | 'nwse' | 'nesw'; line?: { left: number; top: number; width: number; height: number } }

/** The docked cards of a screen in rows, as they stand on the screen now. */
export function measure(board: HTMLElement, screen: Screen): Item[][] {
  const by = new Map<Element, Item[]>(), column = COLUMN.includes(screen)
  for (const el of board.querySelectorAll<HTMLElement>('[data-card]')) {
    const id = el.dataset.card!, home = el.parentElement!
    if (el.closest('.float-card') || CARDS[id]?.screen !== screen || (column && !home.matches('.ast-side, .act-side')) || !el.checkVisibility()) continue
    const key = column ? el : home
    by.set(key, [...(by.get(key) ?? []), { id, box: el.getBoundingClientRect() }])
  }
  return [...by.values()].map((r) => r.sort((a, b) => a.box.left - b.box.left)).sort((a, b) => a[0].box.top - b[0].box.top)
}
const REACH = 4
export function hot(board: HTMLElement, screen: Screen, x: number, y: number, target: Element): Hot | null {
  const area = board.getBoundingClientRect(), free = [...board.querySelectorAll<HTMLElement>('.float-card')].reverse()
  for (const el of free) {
    const box = el.getBoundingClientRect(), e = edges(box, x, y, 6), id = el.querySelector<HTMLElement>('[data-card]')?.dataset.card
    if (e && id && !target.closest('.float-size')) return { edge: { kind: 'free', id, box, area, edges: e }, cursor: (e.l && e.t) || (e.r && e.b) ? 'nwse' : (e.l && e.b) || (e.r && e.t) ? 'nesw' : e.l || e.r ? 'ew' : 'ns' }
    if (x > box.left && x < box.right && y > box.top && y < box.bottom) return null
  }
  const side = COLUMN.includes(screen) && board.querySelector<HTMLElement>('.ast-side, .act-side')
  if (side && side.checkVisibility()) {
    const s = side.getBoundingClientRect(), main = board.querySelector('.ast-main, .act-main')!.getBoundingClientRect(), left = s.left < main.left, from = left ? s.right : main.right, to = left ? main.left : s.left
    if (x >= from - 1 && x <= to + 1 && y > main.top && y < main.bottom) return { edge: { kind: 'side', area, right: left ? -1 : 1 }, cursor: 'ew', line: { left: (from + to) / 2 - 1.5, top: main.top + 12, width: 3, height: main.height - 24 } }
  }
  const rows = measure(board, screen)
  for (const [i, r] of rows.entries()) {
    const top = Math.min(...r.map((c) => c.box.top)), bottom = Math.max(...r.map((c) => c.box.bottom)), left = r[0].box.left, right = r.at(-1)!.box.right
    if (y > top && y < bottom) for (let k = 0; k + 1 < r.length; k++) {
      const a = r[k].box, b = r[k + 1].box
      if (x >= a.right - REACH && x <= b.left + REACH) return { edge: { kind: 'col', row: r, at: k }, cursor: 'ew', line: { left: (a.right + b.left) / 2 - 1.5, top: top + 12, width: 3, height: bottom - top - 24 } }
    }
    const next = rows[i + 1], under = next ? Math.min(...next.map((c) => c.box.top)) : bottom + 9
    if (x > left && x < right && y >= bottom - REACH && y <= under + (next ? REACH : 0)) return { edge: { kind: 'row', rows, at: i }, cursor: 'ns', line: { left: left + 12, top: next ? (bottom + under) / 2 - 1.5 : bottom + 2, width: right - left - 24, height: 3 } }
  }
  return null
}
/** The layout while an edge has been moved by this many pixels. */
export function moved(l: Layout, screen: Screen, e: Edge, dx: number, dy: number, grow: number): Layout {
  const sizes: Record<string, Size> = { ...l.sizes }
  if (e.kind === 'free') { const { box: b, area: a } = e, s = stretch({ x: b.left - a.left, y: b.top - a.top, w: b.width, h: b.height }, e.edges, dx, dy, a.width, a.height); return { ...l, floats: { ...l.floats, [e.id]: { x: s.x / a.width, y: s.y / a.height, w: s.w / a.width, h: s.h / a.height } } } }
  if (e.kind === 'side') {
    // The conversation keeps enough room to be read.
    const now = (l.side?.[screen] ?? 0) * e.area.width || SIDE.get(e) || 0, w = Math.max(312 * grow, Math.min(e.area.width - 560 * grow, now - dx * e.right))
    return { ...l, side: { ...l.side, [screen]: w / e.area.width } }
  }
  if (e.kind === 'col') {
    const [a, b] = [e.row[e.at], e.row[e.at + 1]], both = a.box.width + b.box.width
    const la = Math.min(needOf(a.id) * grow, a.box.width), lb = Math.min(needOf(b.id) * grow, b.box.width), w = Math.max(la, Math.min(both - lb, a.box.width + dx))
    for (const c of e.row) sizes[c.id] = { ...sizes[c.id], w: c === a ? w : c === b ? both - w : c.box.width }
    return { ...l, sizes }
  }
  const tall = (r: Item[]) => Math.max(...r.map((c) => c.box.height)), least = 118 * grow
  e.rows.forEach((r, i) => {
    const h = tall(r), to = i === e.at ? Math.max(least, h + dy) : i === e.at + 1 ? Math.max(least, h - Math.max(least - tall(e.rows[e.at]), dy)) : h
    for (const c of r) sizes[c.id] = { ...sizes[c.id], h: Math.round(to) }
  })
  return { ...l, sizes }
}
/** The width a side column had when somebody took hold of its edge. */
const SIDE = new WeakMap<Edge, number>()

/** Watches the edges of a board. The board shows the line and passes its pointer events on. */
export function useEdges(screen: Screen, board: React.RefObject<HTMLDivElement | null>, room: boolean) {
  const [at, set] = useState<Hot | null>(null), stop = useRef<(() => void) | null>(null), grow = useFit((f) => f.grow)
  useEffect(() => () => stop.current?.(), [])
  const look = (e: React.PointerEvent) => {
    if (stop.current || !room || !board.current || e.buttons || e.pointerType === 'touch') return
    const h = hot(board.current, screen, e.clientX, e.clientY, e.target as Element)
    if (h?.cursor !== at?.cursor || h?.line?.left !== at?.line?.left || h?.line?.top !== at?.line?.top || h?.line?.height !== at?.line?.height) set(h)
  }
  /** True when the press has taken hold of an edge. */
  const press = (e: React.PointerEvent): boolean => {
    if (!room || !board.current || e.button !== 0) return false
    const h = hot(board.current, screen, e.clientX, e.clientY, e.target as Element)
    if (!h) return false
    e.preventDefault()
    const { edge } = h, x0 = e.clientX, y0 = e.clientY, before = useApp.getState().settings.layout, l = layoutNow()
    if (edge.kind === 'side') SIDE.set(edge, board.current.querySelector('.ast-side, .act-side')!.getBoundingClientRect().width)
    let now: Layout | null = null, frame = 0
    set(edge.kind === 'free' ? h : { ...h, line: undefined })
    const from = edge.kind === 'side' ? { ...l, side: { ...l.side, [screen]: undefined } } : l
    const move = (p: PointerEvent) => {
      if (!now && Math.hypot(p.clientX - x0, p.clientY - y0) < 3) return
      now = moved(from, screen, edge, p.clientX - x0, p.clientY - y0, grow)
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(() => now && previewLayout(now))
    }
    const end = (keep: boolean) => {
      stop.current?.()
      stop.current = null
      set(null)
      if (!now) return
      if (keep) setLayout(now, t('The size has been changed.'), before ?? null)
      else useApp.setState((s) => ({ settings: { ...s.settings, layout: before } }))
    }
    const up = () => end(true), off = () => end(false), esc = (k: KeyboardEvent) => { if (k.key === 'Escape') { k.preventDefault(); k.stopPropagation(); end(false) } }
    window.addEventListener('pointermove', move); window.addEventListener('pointerup', up); window.addEventListener('pointercancel', off); window.addEventListener('blur', off); window.addEventListener('keydown', esc, true)
    document.documentElement.dataset.sizing = h.cursor
    stop.current = () => { cancelAnimationFrame(frame); delete document.documentElement.dataset.sizing; window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); window.removeEventListener('pointercancel', off); window.removeEventListener('blur', off); window.removeEventListener('keydown', esc, true) }
    return true
  }
  /** A double click on an edge gives the design back its say. */
  const usual = (e: React.MouseEvent) => {
    const h = room && board.current ? hot(board.current, screen, e.clientX, e.clientY, e.target as Element) : null
    if (!h || h.edge.kind === 'free') return
    const l = layoutNow(), { edge } = h
    if (edge.kind === 'side') { const side = { ...l.side }; delete side[screen]; return setLayout({ ...l, side }, t('The usual size is back.')) }
    const ids = edge.kind === 'col' ? edge.row.map((c) => c.id) : edge.rows.flat().map((c) => c.id), key = edge.kind === 'col' ? 'w' : 'h'
    setLayout({ ...l, sizes: Object.fromEntries(Object.entries(l.sizes ?? {}).map(([id, s]) => { const x = { ...s }; if (ids.includes(id)) delete x[key]; return [id, x] as const }).filter(([, s]) => s.w || s.h)) }, t('The usual size is back.'))
  }
  return { at, look, press, usual, leave: () => { if (!stop.current) set(null) } }
}
/** Larger or smaller from the menu of a card, for people who do not use a mouse. */
export function resizeCard(id: string, by: number) {
  const screen = CARDS[id].screen, board = document.querySelector<HTMLElement>('.board'), l = layoutNow(), grow = useFit.getState().grow, f = l.floats?.[id]
  if (!board) return
  if (f) { const a = board.getBoundingClientRect(), s = stretch({ x: f.x * a.width, y: f.y * a.height, w: f.w * a.width, h: f.h * a.height }, { l: false, t: false, r: true, b: true }, f.w * a.width * by, f.h * a.height * by, a.width, a.height); return setLayout({ ...l, floats: { ...l.floats, [id]: { x: s.x / a.width, y: s.y / a.height, w: s.w / a.width, h: s.h / a.height } } }, t('The size has been changed.')) }
  const rows = measure(board, screen), y = rows.findIndex((r) => r.some((c) => c.id === id)), row = rows[y], x = row?.findIndex((c) => c.id === id) ?? -1
  if (!row || x < 0) return
  let to = l
  const dx = row[x].box.width * by, dy = row[x].box.height * by
  if (row.length > 1) {
    // The card with the most room to spare gives, or takes, what changes.
    const me = row[x], other = row.filter((c) => c !== me).sort((p, q) => q.box.width - needOf(q.id) * grow - (p.box.width - needOf(p.id) * grow))[0]
    to = moved(to, screen, { kind: 'col', row: [me, other, ...row.filter((c) => c !== me && c !== other)], at: 0 }, dx, 0, grow)
  }
  to = y + 1 < rows.length || !y ? moved(to, screen, { kind: 'row', rows, at: y }, 0, dy, grow) : moved(to, screen, { kind: 'row', rows, at: y - 1 }, 0, -dy, grow)
  setLayout(to, t('The size has been changed.'))
}
