import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode, type RefObject } from 'react'
import { CARDS, resolve, setCard } from '../lib/cards'
import { COLUMN, docked, drop, layoutNow, nudge, setLayout, useLayout, useRoom } from '../lib/layout'
import { useFit } from '../lib/fit'
import { t } from '../lib/i18n'
import { resizeCard } from '../lib/resize'
import { useApp } from '../store/app'
import { Icon } from './Icon'

export const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(' ')

export function useSize<T extends Element>(): [RefObject<T | null>, { w: number; h: number }] {
  const ref = useRef<T | null>(null)
  const [s, set] = useState({ w: 0, h: 0 })
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const read = (w: number, h: number) => set((p) => (Math.abs(p.w - w) < 0.5 && Math.abs(p.h - h) < 0.5 ? p : { w, h }))
    const b = el.getBoundingClientRect()
    read(b.width, b.height)
    const o = new ResizeObserver(([e]) => read(e.contentRect.width, e.contentRect.height))
    o.observe(el)
    return () => o.disconnect()
  }, [])
  return [ref, s]
}

/** Corner button of a card: fold it, hide it, or choose all cards. It shows while the pointer or the keyboard is on the card. */
export function CardMenu({ id }: { id: string }) {
  const stored = useApp((s) => s.settings.cards), tall = useFit((s) => s.tall)
  const d = CARDS[id], folded = resolve(id, stored, tall) === 'fold', room = useRoom(), free = !!useLayout().floats?.[id] && room
  const off = (x: string) => resolve(x, stored, tall) === 'off', moved = () => t('“{name}” has been moved.', { name: t(d.title) })
  const release = () => { const c = document.querySelector(`[data-card="${id}"]`)?.getBoundingClientRect(), b = document.querySelector('.board')?.getBoundingClientRect(); if (c && b) { const w = Math.min(0.7, c.width / b.width), h = Math.min(0.7, c.height / b.height); setLayout(drop(layoutNow(), d.screen, id, { kind: 'free', spot: { x: Math.min(1 - w, Math.max(0, (c.left - b.left) / b.width + 0.02)), y: Math.min(1 - h, Math.max(0, (c.top - b.top) / b.height + 0.03)), w, h } }), moved()) } }
  const rows = docked(useLayout(), d.screen, off)
  const step = (way: 'left' | 'right' | 'up' | 'down', label: string, icon: string): MenuItem[] => (nudge(d.screen, id, way, off) ? [{ label, icon, run: () => { const l = nudge(d.screen, id, way, off); if (l) setLayout(l, moved()) } }] : [])
  const moves: MenuItem[] = !room ? [] : free ? [{ label: t('Put it back in its row'), icon: 'grid', run: () => setLayout(drop(layoutNow(), d.screen, id, { kind: 'home' }), moved()) }]
    : !rows.some((r) => r.includes(id)) ? [] : [...step('left', t('Move left'), 'chevronLeft'), ...step('right', t('Move right'), 'chevronRight'), ...step('up', t('Move up'), 'chevronUp'), ...step('down', t('Move down'), 'chevronDown'), { label: t('Place it freely'), icon: 'external', run: release },
      ...(COLUMN.includes(d.screen) ? [{ label: t('Column to the other side'), icon: 'swap', run: () => { const l = layoutNow(); setLayout({ ...l, flip: { ...l.flip, [d.screen]: !l.flip?.[d.screen] } }, t('The column has changed sides.')) } }] : [])]
  const items: MenuItem[] = [
    ...(d.fold ? [{ label: folded ? t('Unfold') : t('Fold to its title'), icon: folded ? 'chevronDown' : 'chevronUp', run: () => setCard(id, folded ? 'on' : 'fold') }] : []),
    ...moves,
    ...(room && (free || rows.some((r) => r.includes(id))) && !folded ? [{ label: t('Larger'), icon: 'plus', run: () => resizeCard(id, 0.14) }, { label: t('Smaller'), icon: 'min', run: () => resizeCard(id, -0.14) }] : []),
    { label: t('Hide this card'), icon: 'eyeOff', run: () => setCard(id, 'off') },
    { label: t('Choose cards…'), icon: 'sliders', run: () => useApp.getState().open({ kind: 'cards', screen: d.screen }) },
  ]
  return <MenuButton items={items} label={t('Options for the card “{name}”', { name: t(d.title) })} className="card-menu"><Icon name="more" size={15} stroke={2.6} /></MenuButton>
}
/** One click folds a card to its title, or opens it again. */
function FoldButton({ id, folded }: { id: string; folded: boolean }) {
  return <IconButton icon="chevronDown" size={13} className={cx('fold-btn', folded && 'shut')} label={folded ? t('Unfold') : t('Fold to its title')} aria-expanded={!folded} onClick={() => setCard(id, folded ? 'on' : 'fold')} />
}

export function Panel({ title, icon, right, className, children, frame = 'dash', headClass, card }: {
  title?: string; icon?: ReactNode; right?: ReactNode; className?: string; children?: ReactNode; frame?: 'dash' | 'main' | 'cyan'; headClass?: string
  /** Name of the card in lib/cards.ts, which gives it a menu, an explanation and the choice to be hidden. */ card?: string
}) {
  const id = useId()
  const stored = useApp((s) => s.settings.cards), tall = useFit((s) => s.tall)
  const def = card ? CARDS[card] : undefined
  const folded = !!card && resolve(card, stored, tall) === 'fold'
  return (
    <section data-card={card} className={cx('panel', `f-${frame}`, className, folded && 'folded')} aria-labelledby={title ? id : undefined}>
      {title && (
        <header className={cx('panel-head', headClass)}>
          {icon}
          <h2 id={id} title={def && title} data-tip={def && t(def.tip)}>{title}</h2>
          {(right || def?.fold) && <div className="panel-right">{!folded && right}{def?.fold && <FoldButton id={card!} folded={folded} />}</div>}
        </header>
      )}
      {!folded && children}
      {card && <CardMenu id={card} />}
    </section>
  )
}

export function Tile({ icon, label, onClick, className, disabled, tip, cmd }: { icon: string; label: string; onClick: () => void; className?: string; disabled?: boolean; tip?: string; cmd?: string }) {
  return (
    <button type="button" className={cx('tile', className)} onClick={onClick} disabled={disabled} title={tip && label} data-tip={tip} data-cmd={cmd}>
      <span className="tile-ic"><Icon name={icon} size={22} stroke={1.85} /></span>
      <span className="tile-tx">{label}</span>
    </button>
  )
}

export function IconButton({ icon, label, size = 20, className, tip, cmd, ...p }: { icon: string; label: string; size?: number; /** What it does, in a sentence. */ tip?: string; /** Command whose shortcut is shown. */ cmd?: string } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" className={cx('icon-btn', className)} aria-label={label} title={label} data-tip={tip} data-cmd={cmd} {...p}>
      <Icon name={icon} size={size} />
    </button>
  )
}

export function Button({ children, tone, icon, className, busy, ...p }: { tone?: 'primary' | 'danger' | 'quiet'; icon?: string; busy?: boolean } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" className={cx('btn', tone, className)} {...p} disabled={p.disabled || busy} aria-busy={busy || undefined}>
      {busy ? <span className="spinner" /> : icon && <Icon name={icon} size={16} />}
      {children}
    </button>
  )
}

export function Switch({ checked, onChange, label, disabled, tip, cmd }: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean; tip?: string; cmd?: string }) {
  return (
    <button type="button" role="switch" aria-checked={checked} aria-label={label} className="switch" disabled={disabled} title={tip && label} data-tip={tip} data-cmd={cmd} onClick={() => onChange(!checked)}>
      <span />
    </button>
  )
}

/** Native select, so keyboard, screen reader and touch behaviour come from the platform. */
export function Select<T extends string>({ value, onChange, options, label, className }: { value: T; onChange: (v: T) => void; options: [T, string][]; label: string; className?: string }) {
  return (
    <span className={cx('select', className)}>
      <select value={value} aria-label={label} onChange={(e) => onChange(e.target.value as T)}>
        {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
      <Icon name="chevronDown" size={12} stroke={2} />
    </span>
  )
}

/** A window may contain another one. Each of them hears only its own Escape. */
export function Dialog({ title, onClose, children, wide, footer, className }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean; footer?: ReactNode; className?: string }) {
  const ref = useRef<HTMLDialogElement>(null)
  const id = useId()
  useEffect(() => {
    const d = ref.current!
    const back = document.activeElement as HTMLElement | null
    if (!d.open) d.showModal()
    // showModal focuses the first control, which is the close button. The dialog knows better.
    d.querySelector<HTMLElement>('[data-autofocus]')?.focus()
    return () => {
      d.close()
      back?.focus?.()
    }
  }, [])
  return (
    <dialog ref={ref} className={cx('dialog', wide && 'wide', className)} aria-labelledby={id} onCancel={(e) => { if (e.target !== ref.current) return; e.preventDefault(); onClose() }} onMouseDown={(e) => e.target === ref.current && onClose()}>
      <div className="panel f-main dialog-in">
        <header className="dialog-head">
          <h2 id={id}>{title}</h2>
          <IconButton icon="close" label={t('Close')} size={16} onClick={onClose} />
        </header>
        <div className="dialog-body">{children}</div>
        {footer && <footer className="dialog-foot">{footer}</footer>}
      </div>
    </dialog>
  )
}

export interface MenuItem { label: string; icon?: string; danger?: boolean; run: () => void }
/** Button with a pop-up menu: arrow keys, Home, End, Escape, and focus returns to the button. */
export function MenuButton({ items, label, className, children }: { items: MenuItem[]; label: string; className?: string; children: ReactNode }) {
  const [pos, setPos] = useState<{ x: number; y: number } | null>(null)
  const btn = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  const shut = useCallback((focus = true) => { setPos(null); if (focus) btn.current?.focus() }, [])
  useEffect(() => {
    if (!pos) return
    // The top layer puts the menu above every panel and every open dialog.
    menu.current?.showPopover?.()
    menu.current?.querySelector('button')?.focus()
    const away = (e: MouseEvent) => !menu.current?.contains(e.target as Node) && !btn.current?.contains(e.target as Node) && shut(false)
    const gone = () => shut(false)
    document.addEventListener('mousedown', away)
    window.addEventListener('blur', gone)
    return () => { document.removeEventListener('mousedown', away); window.removeEventListener('blur', gone) }
  }, [pos, shut])
  const key = (e: React.KeyboardEvent) => {
    const all = [...menu.current!.querySelectorAll('button')]
    const i = all.indexOf(document.activeElement as HTMLButtonElement)
    const to = { ArrowDown: (i + 1) % all.length, ArrowUp: (i - 1 + all.length) % all.length, Home: 0, End: all.length - 1 }[e.key]
    if (to != null) { e.preventDefault(); all[to].focus() }
    if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); e.stopPropagation(); shut() }
  }
  return (
    <>
      <button ref={btn} type="button" className={className} aria-label={label} title={label} aria-haspopup="menu" aria-expanded={!!pos}
        onClick={(e) => {
          e.stopPropagation()
          const b = e.currentTarget.getBoundingClientRect()
          setPos(pos ? null : { x: Math.min(b.left, innerWidth - 220), y: Math.min(b.bottom + 4, innerHeight - items.length * 36 - 20) })
        }}>
        {children}
      </button>
      {pos && (
        <div ref={menu} role="menu" popover="manual" className="menu" style={{ left: pos.x, top: pos.y }} onKeyDown={key}>
          {items.map((m) => (
            <button key={m.label} type="button" role="menuitem" className={cx(m.danger && 'danger')} onClick={(e) => { e.stopPropagation(); shut(); m.run() }}>
              {m.icon && <Icon name={m.icon} size={16} />} {m.label}
            </button>
          ))}
        </div>
      )}
    </>
  )
}

export const Empty = ({ icon, title, children }: { icon: string; title: string; children?: ReactNode }) => (
  <div className="empty"><Icon name={icon} size={30} stroke={1.2} /><strong>{title}</strong>{children && <div>{children}</div>}</div>
)

export function Bar({ value, tone }: { value: number | null; tone: string }) {
  return <div className={cx('bar', tone)} aria-hidden="true"><i style={{ width: `${Math.max(0, Math.min(100, value ?? 0))}%` }} /></div>
}
