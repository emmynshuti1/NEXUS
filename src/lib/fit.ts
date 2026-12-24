import { create } from 'zustand'

/* Larger text needs the layout of a smaller window. The breakpoints of the stylesheet are therefore classes on the root
   element (`w1250` means "at most 1250 wide") that take the text and icon size into account, not media queries, which
   only know the window. `tall` and `wide` mark windows with room to spare, for example after zooming out. */
export const WIDTHS = [1660, 1420, 1250, 1130, 960, 860, 560]
export const HEIGHTS = [925, 760, 560, 420]
export interface Scale { text: number; icon: number; font: string }
export interface Fit { w: number; h: number; /** How much larger than designed the content is. */ grow: number; text: number; tall: boolean; wide: boolean; classes: string }

/** Letters of some typefaces are wider than those of the design. */
const FONT: Record<string, number> = { dyslexic: 1.1, readable: 1.04, system: 1.02 }

export function measure(w: number, h: number, s: Scale): Fit {
  const text = Math.max(1, s.text) * (FONT[s.font] ?? 1)
  const grow = text ** 0.9 * (1 + Math.max(0, s.icon - 1) * 0.3)
  // The sidebar holds short words only, so it gives way later than the rest.
  const W = w / grow, H = h / grow, side = w / grow ** 0.6
  const tall = H >= 1240, wide = W >= 2050
  const classes = [...WIDTHS.filter((x) => (x === 1420 ? side : W) <= x).map((x) => `w${x}`), ...HEIGHTS.filter((x) => H <= x).map((x) => `h${x}`), tall && 'tall', wide && 'wide'].filter(Boolean).join(' ')
  return { w, h, grow, text, tall, wide, classes }
}

let scale: Scale = { text: 1, icon: 1, font: 'nexus' }
const now = () => measure(innerWidth, innerHeight, scale)
export const useFit = create<Fit>(() => now())

export function fit(s?: Partial<Scale>) {
  scale = { ...scale, ...s }
  const f = now(), r = document.documentElement, old = useFit.getState()
  r.className = f.classes
  r.style.setProperty('--t1', String(Math.max(1, scale.text)))
  if (f.w !== old.w || f.h !== old.h || f.grow !== old.grow) useFit.setState(f)
}
fit()
window.addEventListener('resize', () => fit())
