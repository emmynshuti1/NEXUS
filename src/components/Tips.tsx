import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { t } from '../lib/i18n'
import { useApp } from '../store/app'

interface Tip { el: HTMLElement; title: string; text: string; keys: string }
/** Shown when a line is cut off with dots, so that no text is out of reach. */
const cut = (e: HTMLElement) => e.childElementCount === 0 && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).textOverflow === 'ellipsis'

/** One tooltip for the whole application. It takes over `title`, adds the explanation in `data-tip` and the shortcut of the
    command in `data-cmd`. It opens for the pointer and the keyboard, can be pointed at, and closes with Escape. */
export function Tips() {
  const mode = useApp((s) => s.settings.tooltips ?? 'full')
  const [tip, set] = useState<Tip | null>(null)
  const [pos, setPos] = useState({ x: 0, y: 0, ready: false })
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    let timer = 0, el: HTMLElement | null = null, last = 0
    const back = () => { if (el?.dataset.title != null) { el.title = el.dataset.title; delete el.dataset.title } }
    const hide = (now = false) => { clearTimeout(timer); back(); el = null; timer = window.setTimeout(() => set(null), now ? 0 : 120) }
    const read = (e: HTMLElement): Tip | null => {
      const keys = e.dataset.cmd ? useApp.getState().settings.shortcuts?.[e.dataset.cmd] ?? '' : ''
      const title = e.dataset.title ?? e.title, text = mode === 'full' ? e.dataset.tip ?? '' : ''
      return title || text ? { el: e, title, text, keys } : null
    }
    const show = (target: HTMLElement, wait: number) => {
      const e = target.closest<HTMLElement>('[title],[data-title],[data-tip]') ?? (cut(target) ? target : null)
      if (e === el && e) return
      if (box.current?.contains(target)) { clearTimeout(timer); return }
      if (!e) return el ? hide() : undefined
      clearTimeout(timer)
      back()
      el = e
      const found = read(e) ?? (cut(target) ? { el: e, title: target.textContent ?? '', text: '', keys: '' } : null)
      // The browser would otherwise show its own grey box on top.
      if (e.title) { e.dataset.title = e.title; e.removeAttribute('title') }
      if (!found || mode === 'off') return
      timer = window.setTimeout(() => { if (el?.isConnected) { setPos((p) => ({ ...p, ready: false })); set(found); last = Date.now() } }, Date.now() - last < 600 ? 60 : wait)
    }
    const over = (e: PointerEvent) => { if (e.pointerType !== 'touch' && e.target instanceof HTMLElement || e.target instanceof SVGElement) show((e.target instanceof SVGElement ? e.target.closest<HTMLElement>('button,li,span,div,header')! : e.target as HTMLElement) ?? document.body, 450) }
    // Only for somebody who moves with the keys. A window that opens puts the focus somewhere by itself.
    let moving = false
    const focus = (e: FocusEvent) => { if (moving && e.target instanceof HTMLElement && e.target.matches(':focus-visible') && !e.target.matches('input,textarea')) show(e.target, 700) }
    const key = (e: KeyboardEvent) => { moving = e.key === 'Tab' || e.key.startsWith('Arrow'); if (e.key === 'Escape' || !['Tab', 'Shift', 'Control', 'Alt'].includes(e.key)) hide(true) }
    const now = () => hide(true)
    document.addEventListener('pointerover', over)
    document.addEventListener('focusin', focus)
    document.addEventListener('focusout', now)
    document.addEventListener('pointerdown', now)
    document.addEventListener('scroll', now, true)
    document.addEventListener('keydown', key, true)
    window.addEventListener('blur', now)
    document.documentElement.addEventListener('pointerleave', now)
    return () => {
      hide(true)
      document.removeEventListener('pointerover', over); document.removeEventListener('focusin', focus); document.removeEventListener('focusout', now); document.removeEventListener('pointerdown', now)
      document.removeEventListener('scroll', now, true); document.removeEventListener('keydown', key, true); window.removeEventListener('blur', now); document.documentElement.removeEventListener('pointerleave', now)
    }
  }, [mode])
  useLayoutEffect(() => {
    const b = box.current
    if (!tip || !b) return
    // The top layer keeps it above dialogs.
    b.showPopover?.()
    const a = tip.el.getBoundingClientRect(), r = b.getBoundingClientRect(), gap = 8
    const below = a.bottom + gap + r.height < innerHeight - 6
    const x = Math.max(8, Math.min(innerWidth - r.width - 8, a.left + Math.min(a.width, 260) / 2 - r.width / 2))
    setPos({ x, y: below ? a.bottom + gap : Math.max(6, a.top - gap - r.height), ready: true })
  }, [tip])
  if (!tip) return null
  return (
    <div ref={box} role="tooltip" popover="manual" className="tip" style={{ left: pos.x, top: pos.y, visibility: pos.ready ? 'visible' : 'hidden' }}>
      {(tip.title || tip.keys) && <b>{tip.title}{tip.keys && <kbd>{tip.keys}</kbd>}</b>}
      {tip.text && <p>{t(tip.text)}</p>}
    </div>
  )
}
