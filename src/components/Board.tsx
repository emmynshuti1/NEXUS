import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { CARDS } from '../lib/cards'
import { drop, COLUMN, edges, fitSpot, stretch, layoutNow, setLayout, useArranged, useLayout, useRoom, zone, type Box, type Drop, type Spot } from '../lib/layout'
import { useEdges } from '../lib/resize'
import { t } from '../lib/i18n'
import type { Screen } from '../lib/types'
import { Icon } from './Icon'
import { cx } from './ui'

/* Cards are moved with the pointer alone, because the drag and drop of web pages belongs to files in this window. */

interface Held { id: string; title: string; icon: string; x: number; y: number; dx: number; dy: number; w: number; h: number; to: Drop | null; flip?: boolean }
const PRESS = 'button,input,select,textarea,a,label,[role="menu"],[role="slider"],.chart'

/** The area of a screen whose cards can be moved. `show` draws a card by its name. */
export function Board({ screen, className, style, children, show }: { screen: Screen; className?: string; style?: CSSProperties; children: ReactNode; show: (id: string) => ReactNode }) {
  const area = useRef<HTMLDivElement>(null), { free } = useArranged(screen), room = useRoom()
  const [held, setHeld] = useState<Held | null>(null)
  const stop = useRef<(() => void) | null>(null), size = useEdges(screen, area, room)
  useEffect(() => () => stop.current?.(), [])
  const grab = (e: React.PointerEvent) => {
    if (size.press(e)) return
    const at = e.target as HTMLElement
    if (e.button !== 0 || !room || at.closest(PRESS) || !at.closest('.panel-head, .screen-head, .card > header, .timeline > header, .hero-in, .card-grip')) return
    const card = at.closest<HTMLElement>('[data-card]'), id = card?.dataset.card, box = area.current
    if (!card || !box || !id || !CARDS[id] || CARDS[id].screen !== screen || !(COLUMN.includes(screen) ? card.closest('.float-card, .ast-side, .act-side') : true)) return
    const r = card.getBoundingClientRect(), from = { x: e.clientX, y: e.clientY }, a = box.getBoundingClientRect()
    const boxes: Box[] = [...box.querySelectorAll<HTMLElement>('[data-card]')].filter((x) => !x.closest('.float-card') && x.dataset.card !== id).map((x) => { const b = x.getBoundingClientRect(); return { id: x.dataset.card!, l: b.left, t: b.top, r: b.right, b: b.bottom } })
    const column = COLUMN.includes(screen)
    let now: Held | null = null
    const move = (p: PointerEvent) => {
      if (!now && Math.hypot(p.clientX - from.x, p.clientY - from.y) < 6) return
      p.preventDefault()
      const side = column && box.querySelector('.ast-side, .act-side')?.getBoundingClientRect()
      const left = !!layoutNow().flip?.[screen]
      const flip = !!side && (left ? p.clientX > a.right - 46 : p.clientX < a.left + 46)
      now = { id, title: t(CARDS[id].title), icon: CARDS[id].icon, x: p.clientX, y: p.clientY, dx: from.x - r.left, dy: from.y - r.top, w: r.width, h: r.height, flip, to: flip ? null : zone(boxes, id, p.clientX, p.clientY, column) }
      setHeld(now)
      document.documentElement.dataset.moving = 'yes'
    }
    const end = (keep: boolean) => {
      stop.current?.()
      stop.current = null
      const h = now
      setHeld(null)
      if (!h || !keep) return
      // The press that ended the move must not count as a click.
      const swallow = (c: MouseEvent) => { c.stopPropagation(); c.preventDefault() }
      window.addEventListener('click', swallow, true)
      setTimeout(() => window.removeEventListener('click', swallow, true), 0)
      const l = layoutNow(), name = t('“{name}” has been moved.', { name: h.title })
      if (h.flip) return setLayout({ ...l, flip: { ...l.flip, [screen]: !l.flip?.[screen] } }, t('The column has changed sides.'))
      const over = h.to ?? { kind: 'free' as const, spot: fitSpot({ x: h.x - h.dx - a.left, y: h.y - h.dy - a.top, w: h.w, h: h.h }, a.width, a.height) }
      setLayout(drop(l, screen, id, over), name)
    }
    const up = () => end(true), esc = (k: KeyboardEvent) => { if (k.key === 'Escape') { k.preventDefault(); k.stopPropagation(); end(false) } }, off = () => end(false)
    window.addEventListener('pointermove', move)
    window.addEventListener('pointerup', up)
    window.addEventListener('pointercancel', off)
    window.addEventListener('blur', off)
    window.addEventListener('keydown', esc, true)
    stop.current = () => { delete document.documentElement.dataset.moving; window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); window.removeEventListener('pointercancel', off); window.removeEventListener('blur', off); window.removeEventListener('keydown', esc, true) }
  }
  return (
    <div ref={area} className={cx('board', className, size.at && `size-${size.at.cursor}`)} style={style} onPointerDown={grab} onPointerMove={size.look} onPointerLeave={size.leave} onDoubleClick={size.usual}>
      {children}
      {free.map(([id, s], i) => <FreeCard key={id} id={id} spot={s} z={i} area={area}>{show(id)}</FreeCard>)}
      {size.at?.line && !held && <span className={cx('size-line', size.at.cursor)} style={size.at.line} aria-hidden="true" />}
      {held && <Ghost held={held} area={area} />}
    </div>
  )
}

function FreeCard({ id, spot, z, area, children }: { id: string; spot: Spot; z: number; area: React.RefObject<HTMLDivElement | null>; children: ReactNode }) {
  const [live, set] = useState<Spot | null>(null)
  const s = live ?? spot
  const size = (e: React.PointerEvent) => {
    const a = area.current?.getBoundingClientRect()
    if (!a || e.button !== 0) return
    e.preventDefault()
    e.stopPropagation()
    const el = e.currentTarget as HTMLElement, x0 = e.clientX, y0 = e.clientY
    let now = spot
    el.setPointerCapture(e.pointerId)
    const move = (p: PointerEvent) => {
      const x = spot.x * a.width, y = spot.y * a.height
      now = { ...fitSpot({ x, y, w: Math.min(a.width - x, spot.w * a.width + p.clientX - x0), h: Math.min(a.height - y, spot.h * a.height + p.clientY - y0) }, a.width, a.height) }
      set(now)
    }
    const up = () => { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up); set(null); const l = layoutNow(); setLayout({ ...l, floats: { ...l.floats, [id]: now } }) }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up)
  }
  const key = (e: React.KeyboardEvent) => {
    const step = { ArrowRight: [0.03, 0], ArrowLeft: [-0.03, 0], ArrowDown: [0, 0.03], ArrowUp: [0, -0.03] }[e.key], a = area.current?.getBoundingClientRect()
    if (!step || !a) return
    e.preventDefault()
    const l = layoutNow()
    setLayout({ ...l, floats: { ...l.floats, [id]: fitSpot({ x: spot.x * a.width, y: spot.y * a.height, w: Math.min(1 - spot.x, spot.w + step[0]) * a.width, h: Math.min(1 - spot.y, spot.h + step[1]) * a.height }, a.width, a.height) } })
  }
  // A click brings it to the front.
  const front = () => { const l = layoutNow(), all = Object.keys(l.floats ?? {}); if (all.at(-1) !== id && l.floats?.[id]) { const { [id]: me, ...rest } = l.floats; setLayout({ ...l, floats: { ...rest, [id]: me } }) } }
  return (
    <div className="float-card" style={{ left: `${s.x * 100}%`, top: `${s.y * 100}%`, width: `${s.w * 100}%`, height: `${s.h * 100}%`, zIndex: 30 + z }} onPointerUp={front}>
      {children}
      <button type="button" className="float-size" aria-label={t('Change the size of “{name}”', { name: t(CARDS[id].title) })} title={t('Drag to change the size')} onPointerDown={size} onKeyDown={key}><Icon name="corner" size={13} /></button>
    </div>
  )
}

/** What will happen when the card is let go. */
function Ghost({ held: h, area }: { held: Held; area: React.RefObject<HTMLDivElement | null> }) {
  const target = h.to && 'of' in h.to ? h.to.of : h.to?.kind === 'swap' ? h.to.with : null
  const all = [...(area.current?.querySelectorAll<HTMLElement>('[data-card]') ?? [])].filter((x) => !x.closest('.float-card') && x.dataset.card !== h.id)
  const box = target ? all.find((x) => x.dataset.card === target)?.getBoundingClientRect() : null
  let mark: CSSProperties | null = null
  if (box && h.to?.kind === 'row') { const row = [...(all.find((x) => x.dataset.card === target)?.parentElement?.children ?? [])].map((x) => x.getBoundingClientRect()), l = Math.min(...row.map((r) => r.left)), rr = Math.max(...row.map((r) => r.right)); mark = { left: l, width: rr - l, top: (h.to.after ? box.bottom + 3 : box.top - 9), height: 6 } }
  if (box && h.to?.kind === 'beside') mark = { left: h.to.after ? box.right + 3 : box.left - 9, width: 6, top: box.top, height: box.height }
  const word = h.flip ? t('Move the column to this side') : h.to?.kind === 'swap' ? t('Swap places') : h.to ? t('Put it here') : t('Leave it here')
  return (
    <div className="moving" aria-hidden="true">
      {all.map((x) => { const r = x.getBoundingClientRect(), on = h.to?.kind === 'swap' && h.to.with === x.dataset.card; return <span key={x.dataset.card} className={cx('swap-spot', on && 'on')} style={{ left: r.left + r.width / 2, top: r.top + r.height / 2 }}><Icon name="swap" size={on ? 22 : 17} /></span> })}
      {mark && <span className="drop-mark" style={mark} />}
      <div className={cx('held', (h.to || h.flip) && 'small')} style={{ left: h.x - (h.to || h.flip ? 90 : h.dx), top: h.y - (h.to || h.flip ? 24 : h.dy), width: h.to || h.flip ? 180 : h.w, height: h.to || h.flip ? 48 : h.h }}><Icon name={h.icon} size={20} /><b>{h.title}</b><small>{word}</small></div>
      <p className="move-help">{t('Drop it anywhere. On the middle of a card both change places, at an edge it moves in. Esc cancels.')}</p>
    </div>
  )
}

/** The sidebar: on the left, on the right, or lying freely above the page. */
export function useBar() {
  const l = useLayout(), small = useRoom() ? '' : 'small', { bar } = l
  const narrow = document.documentElement.classList.contains('w1420')
  const free = !small && !narrow ? bar?.free : undefined
  const right = !!bar?.right && !document.documentElement.classList.contains('w860')
  return { right, free, w: bar?.w, className: cx(right && !free && 'bar-right', free && 'bar-free'), style: { ...(bar?.w ? { '--bar': `${bar.w}px` } : {}), ...(free ? { '--fx': `${free.x * 100}%`, '--fy': `${free.y * 100}%`, '--fw': `${free.w * 100}%`, '--fh': `${free.h * 100}%` } : {}) } as CSSProperties }
}
export type Way = 'left' | 'right' | 'free'
export function placeBar(way: Way, at?: Spot) {
  const l = layoutNow(), bar = { ...l.bar }
  delete bar.free
  delete bar.right
  if (way === 'right') bar.right = true
  if (way === 'free') bar.free = at ?? { x: 0.06, y: 0.14, w: 0.18, h: 0.78 }
  setLayout({ ...l, bar }, t('The sidebar has been moved.'))
}
const MIN = { w: 210, h: 320 }
const cursorOf = (e: NonNullable<ReturnType<typeof edges>>) => ((e.l && e.t) || (e.r && e.b) ? 'nwse' : (e.l && e.b) || (e.r && e.t) ? 'nesw' : e.l || e.r ? 'ew' : 'ns')
/** A sidebar that lies freely can be taken at each of its edges, like a window. */
function stretchBar(e: React.PointerEvent<HTMLElement>): boolean {
  const r = e.currentTarget.getBoundingClientRect(), app = e.currentTarget.closest<HTMLElement>('.app')!, a = app.getBoundingClientRect(), at = (e.target as HTMLElement).closest('.side-grip') ? null : edges(r, e.clientX, e.clientY, 5)
  if (!at || document.documentElement.classList.contains('w1420')) return false
  e.preventDefault()
  const x0 = e.clientX, y0 = e.clientY, from = { x: r.left - a.left, y: r.top - a.top, w: r.width, h: r.height }
  let now: Spot | null = null
  const go = (p: PointerEvent) => { const s = stretch(from, at, p.clientX - x0, p.clientY - y0, a.width, a.height, MIN); now = { x: s.x / a.width, y: s.y / a.height, w: s.w / a.width, h: s.h / a.height }; for (const [k, v] of [['--fx', now.x], ['--fy', now.y], ['--fw', now.w], ['--fh', now.h]] as const) app.style.setProperty(k, `${v * 100}%`) }
  const up = () => { window.removeEventListener('pointermove', go); window.removeEventListener('pointerup', up); delete document.documentElement.dataset.sizing; if (now) { const l = layoutNow(); setLayout({ ...l, bar: { ...l.bar, free: now } }) } }
  document.documentElement.dataset.sizing = cursorOf(at)
  window.addEventListener('pointermove', go); window.addEventListener('pointerup', up)
  return true
}
/** Moving the sidebar by any part of it that is not a button, and changing its width at its inner edge. */
export function useBarDrag() {
  const [ghost, set] = useState<{ x: number; y: number; w: number; h: number; way: Way } | null>(null)
  const move = (e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest(PRESS) || document.documentElement.classList.contains('w860')) return
    if (layoutNow().bar?.free && stretchBar(e)) return
    const el = e.currentTarget, app = el.closest('.app')!.getBoundingClientRect(), r = el.getBoundingClientRect(), dx = e.clientX - r.left, dy = e.clientY - r.top, x0 = e.clientX, y0 = e.clientY
    const free = !document.documentElement.classList.contains('w1420')
    let now: typeof ghost = null
    const go = (p: PointerEvent) => {
      if (!now && Math.hypot(p.clientX - x0, p.clientY - y0) < 7) return
      const way: Way = p.clientX < app.left + 130 ? 'left' : p.clientX > app.right - 130 ? 'right' : free ? 'free' : p.clientX < app.left + app.width / 2 ? 'left' : 'right'
      now = way === 'free' ? { x: p.clientX - dx, y: p.clientY - dy, w: Math.max(r.width, 230), h: Math.min(r.height, app.height * 0.8), way } : { x: way === 'left' ? app.left + 12 : app.right - r.width - 12, y: r.top > app.top + 90 ? app.top + 94 : r.top, w: r.width, h: app.height - 116, way }
      set(now)
      document.documentElement.dataset.moving = 'yes'
    }
    const end = (keep: boolean) => {
      window.removeEventListener('pointermove', go); window.removeEventListener('pointerup', up); window.removeEventListener('keydown', esc, true); window.removeEventListener('blur', off)
      delete document.documentElement.dataset.moving
      const g = now
      set(null)
      if (g && keep) placeBar(g.way, g.way === 'free' ? fitSpot({ x: g.x - app.left, y: g.y - app.top, w: g.w, h: g.h }, app.width, app.height, { w: 210, h: 320 }) : undefined)
    }
    const up = () => end(true), off = () => end(false), esc = (k: KeyboardEvent) => { if (k.key === 'Escape') { k.stopPropagation(); end(false) } }
    window.addEventListener('pointermove', go); window.addEventListener('pointerup', up); window.addEventListener('keydown', esc, true); window.addEventListener('blur', off)
  }
  const width = (e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0) return
    e.preventDefault()
    e.stopPropagation()
    const el = e.currentTarget, app = el.closest<HTMLElement>('.app')!, a = app.getBoundingClientRect(), l = layoutNow(), right = !!l.bar?.right, free = l.bar?.free, s = el.closest('.side')!.getBoundingClientRect()
    let done: (() => void) | null = null
    el.setPointerCapture(e.pointerId)
    const go = (p: PointerEvent) => {
      if (free) {
        const f = fitSpot({ x: s.left - a.left, y: s.top - a.top, w: Math.min(a.right - s.left, p.clientX - s.left), h: Math.min(a.bottom - s.top, p.clientY - s.top) }, a.width, a.height, { w: 210, h: 320 })
        app.style.setProperty('--fw', `${f.w * 100}%`); app.style.setProperty('--fh', `${f.h * 100}%`)
        done = () => setLayout({ ...layoutNow(), bar: { ...layoutNow().bar, free: f } })
      } else {
        const w = Math.round(Math.min(460, Math.max(210, right ? a.right - p.clientX : p.clientX - a.left)))
        app.style.setProperty('--bar', `${w}px`)
        done = () => setLayout({ ...layoutNow(), bar: { ...layoutNow().bar, w } })
      }
    }
    const up = () => { el.removeEventListener('pointermove', go); el.removeEventListener('pointerup', up); done?.() }
    el.addEventListener('pointermove', go)
    el.addEventListener('pointerup', up)
  }
  const view = ghost && <div className="moving" aria-hidden="true"><div className="held" style={{ left: ghost.x, top: ghost.y, width: ghost.w, height: ghost.h }}><Icon name="sidebar" size={22} /><b>{t('Sidebar')}</b><small>{ghost.way === 'left' ? t('On the left') : ghost.way === 'right' ? t('On the right') : t('Leave it here')}</small></div></div>
  const look = (e: React.PointerEvent<HTMLElement>) => { if (e.buttons) return; const at = layoutNow().bar?.free && !(e.target as HTMLElement).closest('.side-grip') ? edges(e.currentTarget.getBoundingClientRect(), e.clientX, e.clientY, 5) : null, c = at ? `${cursorOf(at)}-resize` : ''; if (e.currentTarget.style.cursor !== c) e.currentTarget.style.cursor = c }
  return { move, look, width, view }
}
