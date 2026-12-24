import { shift, type Look } from './theme'

/** Panel borders are nine-slice SVG images built here, so every panel shares one geometry and costs no layout work. */
export interface FrameStyle { corner: string; edge: string; edgeMid: string; inner: string; glow: number; ticks: 'none' | 'right' | 'both' }

const uri = (svg: string) => `url("data:image/svg+xml,${encodeURIComponent(svg)}")`

export const PAD = 8
export const SLICE = 40

/** 9-slice sheet: corners of SLICE px, one stretched middle, PAD px of outside glow. */
export function panelFrame(s: FrameStyle, c = 6.5): string {
  const n = SLICE * 3, a = 0.7, b = n - 0.7, g = 18, h = 19.6
  // One corner bracket, mirrored into the other three.
  const bracket = `M${a} ${g + 1.5}V${c + a}L${c + a} ${a}H${g}`
  const flip = [`<g>`, `<g transform="matrix(-1 0 0 1 ${n} 0)">`, `<g transform="matrix(1 0 0 -1 0 ${n})">`, `<g transform="matrix(-1 0 0 -1 ${n} ${n})">`]
  const brackets = flip.map((o) => `${o}<path d="${bracket}"/></g>`).join('')
  const tick = `M5.6 17V11L11 5.6H17.5`
  const ticks = s.ticks === 'none' ? '' : (s.ticks === 'right' ? [1] : [0, 1, 2, 3]).map((i) => `${flip[i]}<path d="${tick}"/></g>`).join('')
  const v = (x: number) => `M${x} ${h + 2}V${n - h - 2}`
  const o = (y: number) => `M${h} ${y}H${n - h}`
  const grad = (id: string, x: number, y: number) =>
    `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${x ? SLICE : 0}" y1="${y ? SLICE : 0}" x2="${x ? SLICE * 2 : 0}" y2="${y ? SLICE * 2 : 0}"><stop offset="0" stop-color="${s.edge}"/><stop offset=".5" stop-color="${s.edgeMid}"/><stop offset="1" stop-color="${s.edge}"/></linearGradient>`
  const edges = `<path stroke="url(#h)" d="${o(a)}${o(b)}"/><path stroke="url(#v)" d="${v(a)}${v(b)}"/>`
  const outline = `M${a} ${c + a}L${c + a} ${a}H${b - c}L${b} ${c + a}V${b - c}L${b - c} ${b}H${c + a}L${a} ${b - c}Z`
  return uri(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${-PAD} ${-PAD} ${n + PAD * 2} ${n + PAD * 2}" width="${n + PAD * 2}" height="${n + PAD * 2}"><defs>${grad('h', 1, 0)}${grad('v', 0, 1)}<filter id="f" filterUnits="userSpaceOnUse" x="${-PAD}" y="${-PAD}" width="${n + PAD * 2}" height="${n + PAD * 2}"><feGaussianBlur stdDeviation="2.6"/></filter></defs><g fill="none" stroke-width="1.3"><path d="${outline}" stroke="${s.corner}" stroke-width="3" opacity="${(0.24 * s.glow).toFixed(3)}" filter="url(#f)"/>${edges}<g stroke="${s.corner}" stroke-width="1.5">${brackets}</g><g stroke="${s.inner}" stroke-width="1.1">${ticks}</g></g></svg>`,
  )
}

const PLAIN: Look = { hue: 0, lb: 0, lk: 1 }

/** Assistant bubble: a tail towards the avatar, a rounded top right corner and a hatched bottom right corner. */
export function bubbleFrame(glow: number, hc: boolean, k: Look = PLAIN): string {
  const S = 60, n = S * 3, T = 14
  const c = shift(hc ? '#8fdcff' : '#2c9be0', k), e = shift(hc ? '#6fc4f5' : '#1b6fae', k)
  const x0 = 0.7, x1 = n - 0.7, y0 = 0.7, y1 = n - 0.7
  const d = `M${x0 - T} ${y0}H${x1 - 9}Q${x1} ${y0} ${x1} ${y0 + 10}V${y1 - 15}L${x1 - 13} ${y1}H${x0 + 8}L${x0} ${y1 - 8}V${y0 + 17}Z`
  return uri(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${-T - 4} -8 ${n + T + 12} ${n + 16}" width="${n + T + 12}" height="${n + 16}"><defs><filter id="f" filterUnits="userSpaceOnUse" x="-20" y="-8" width="${n + 28}" height="${n + 16}"><feGaussianBlur stdDeviation="2.8"/></filter></defs><g fill="none"><path d="${d}" stroke="${c}" stroke-width="3" opacity="${(0.4 * glow).toFixed(3)}" filter="url(#f)"/><path d="${d}" stroke="${e}" stroke-width="1.3"/><path d="M${x1 - 40} ${y0}H${x1 - 9}Q${x1} ${y0} ${x1} ${y0 + 10}V44M${x1} ${y1 - 34}V${y1 - 15}L${x1 - 13} ${y1}H${x1 - 52}M${x0} 44V${y0 + 17}L${x0 - T} ${y0}H30" stroke="${c}" stroke-width="1.5"/><path d="M${x1 - 29} ${y1}L${x1} ${y1 - 33}" stroke="${c}" stroke-width="1" opacity=".6"/><path d="M${x1 - 14} ${y1 - 9}l7 -8" stroke="${c}" stroke-width="1.6"/></g></svg>`,
  )
}

export function applyFrames(glow: number, highContrast: boolean, k: Look = PLAIN) {
  const r = document.documentElement.style
  const hc = (a: string, b: string) => shift(highContrast ? b : a, k)
  const set = (name: string, s: Omit<FrameStyle, 'glow'>) => r.setProperty(name, panelFrame({ ...s, glow }))
  set('--frame-dash', { corner: hc('#3b86c6', '#a5e3ff'), edge: hc('#1d5288', '#7cc8f2'), edgeMid: hc('#1a4676', '#7cc8f2'), inner: hc('#1b4a78', '#1b4a78'), ticks: 'right' })
  set('--frame-main', { corner: hc('#439fdd', '#a5e3ff'), edge: hc('#1f66a4', '#7cc8f2'), edgeMid: hc('#1a5088', '#7cc8f2'), inner: hc('#1b568c', '#1b568c'), ticks: 'both' })
  set('--frame-cyan', { corner: hc('#36d6f2', '#b0f4ff'), edge: hc('#1f9ccc', '#7cdcf2'), edgeMid: hc('#1868a4', '#7cdcf2'), inner: hc('#1d5f9c', '#1d5f9c'), ticks: 'both' })
  r.setProperty('--frame-bubble', bubbleFrame(glow, highContrast, k))
}
