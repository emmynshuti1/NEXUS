/* One set of colours, three knobs. Every colour of the design is written as the original hex value. The build turns each
   into a formula of --hue, --lb and --lk (see scripts/theme-plugin.mjs), and `tint` does the same for colours in SVG.
   With hue 0, lb 0 and lk 1 the formulas return the original design exactly.
   The formulas work in OKLCH, where equal lightness looks equally light in every hue, so contrast survives any accent.
   Colours in capital letters carry a meaning, such as the lines of a chart, and keep their hue. */
export interface Look { hue: number; lb: number; lk: number }
export const SIGNAL = { light: [0.29, 0.28], dark: [0, 1] }

/** Hue offsets from the blue of the design, and the matching rotation for the globe, which is painted in RGB. */
export const ACCENTS: Record<string, { hue: number; spin: number }> = {
  blue: { hue: 0, spin: 0 }, teal: { hue: -52, spin: -28 }, green: { hue: -92, spin: -62 }, violet: { hue: 50, spin: 52 }, magenta: { hue: 104, spin: 112 }, amber: { hue: -174, spin: -172 },
}
export const BASE = 245

export function look(theme: string, accent: string, custom: number, systemDark: boolean): Look & { light: boolean; spin: number } {
  const own = ((custom - BASE + 540) % 360) - 180
  const { hue, spin } = accent === 'custom' ? { hue: own, spin: own } : (ACCENTS[accent] ?? ACCENTS.blue)
  const light = theme === 'light' || (theme === 'system' && !systemDark)
  // Light turns the lightness scale over: the darkest surface becomes nearly white, the palest text nearly black.
  return { hue, spin, light, ...(light ? { lb: 1.085, lk: -0.96 } : theme === 'midnight' ? { lb: -0.075, lk: 1.07 } : { lb: 0, lk: 1 }) }
}

function hueOf(hex: string): [number, number, number] {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
  const hi = Math.max(r, g, b), lo = Math.min(r, g, b), d = hi - lo, l = (hi + lo) / 2
  if (!d) return [0, 0, l]
  return [(hi === r ? ((g - b) / d + 6) % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4) * 60, d / (1 - Math.abs(2 * l - 1)), l]
}
/** The accent moves only the blues of the design. Green for "fine" or red for "danger" stay what they are. */
export const follows = (hex: string) => { const [h, s] = hueOf(hex); return h >= 181 && h <= 234 && s > 0.12 && !/[A-F]/.test(hex) }

/** Bright greens, reds, oranges and violets. Turned over they would all become black, so light themes only darken them. */
const signal = (hex: string) => { const [h, s, l] = hueOf(hex); return s > 0.3 && l > 0.42 && (h < 181 || h > 234 || /[A-F]/.test(hex)) }

/** For stylesheets and SVG inside the page. The same text serves every theme, so nothing has to be drawn again. */
export const tint = (hex: string) => `oklch(from ${hex} ${signal(hex) ? 'calc(var(--sb,0) + var(--sk,1)*l)' : 'calc(var(--lb,0) + var(--lk,1)*l)'} c ${follows(hex) ? 'calc(h + var(--hue,0))' : 'h'})`
/** The same with fixed numbers, for images, which cannot see CSS variables. */
export const shift = (hex: string, k: Look) => (!k.hue && k.lk === 1 && !k.lb ? hex : `oklch(from ${hex} calc(${k.lb} + ${k.lk}*l) c ${follows(hex) ? `calc(h + ${k.hue})` : 'h'})`)
