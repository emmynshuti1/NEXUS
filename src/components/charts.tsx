import { useMemo, useState } from 'react'
import { useFit } from '../lib/fit'
import { clock } from '../lib/format'
import { t } from '../lib/i18n'
import { cx, useSize } from './ui'

export const TONES = { cpu: '#1e9dff', memory: '#14e8d4', storage: '#8b5cff', battery: '#5ef08c' } as const

/** Ring gauge. The large form has an outer hairline and a notch at the top, as in the System screen. */
export function Gauge({ value, tone, big, label, sub, waiting }: { value: number | null; tone: keyof typeof TONES; big?: boolean; label: string; sub: string; waiting?: boolean }) {
  const S = big ? 172 : 104, c = S / 2, r = big ? 70 : 46, w = big ? 9.5 : 6.6
  // Whole percents, as written inside. The ring glides only when much has changed: gliding draws the glow anew for
  // every frame of the screen, and with a reading every two seconds that kept the graphics busy all the time.
  const v = value == null ? 0 : Math.max(0, Math.min(100, Math.round(value))) / 100
  const [was, setWas] = useState({ v, far: false })
  if (was.v !== v) setWas({ v, far: Math.abs(was.v - v) >= 0.1 })
  const notch = big ? 13 : 0
  const L = 2 * Math.PI * r, span = (360 - notch * 2) / 360
  return (
    <div className={cx('gauge', big && 'big', tone)} role="img" aria-label={`${label}: ${waiting ? t('Loading') : value == null ? t('not available') : `${Math.round(value)}%`}`}>
      <svg viewBox={`0 0 ${S} ${S}`} aria-hidden="true">
        {big && <circle cx={c} cy={c} r={82} className="g-out" pathLength={360} strokeDasharray="352 8" transform={`rotate(-86 ${c} ${c})`} />}
        <circle cx={c} cy={c} r={r} className="g-track" strokeWidth={w} />
        {big && <circle cx={c} cy={c} r={r} className="g-notch" strokeWidth={w + 0.5} pathLength={360} strokeDasharray={`${notch - 1} 1.5 ${notch - 1} 400`} transform={`rotate(${-90 - notch + 0.6} ${c} ${c})`} />}
        <circle cx={c} cy={c} r={r} className="g-val" strokeWidth={w} strokeDasharray={`${L * span * v} ${L}`} transform={`rotate(${-90 + notch} ${c} ${c})`} style={{ opacity: v > 0 ? 1 : 0, transition: was.far ? undefined : 'none' }} />
      </svg>
      <div className="g-text"><b>{waiting ? '…' : value == null ? 'N/A' : `${Math.round(value)}%`}</b><span style={{ '--k': Math.max(0.6, Math.min(1, 10.5 / sub.length)) } as React.CSSProperties}>{sub}</span></div>
    </div>
  )
}

const line = (p: [number, number][]) => p.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('')

/** Small trend line. The vertical range follows the data so that quiet resources still show movement. */
export function Spark({ values, color, dots, height = 40, fill = true, range }: { values: (number | null)[]; color: string; dots?: boolean; height?: number; fill?: boolean; range?: [number, number] }) {
  const [ref, { w }] = useSize<HTMLDivElement>()
  const v = values.filter((x): x is number => x != null)
  const d = useMemo(() => {
    if (v.length < 2 || !w) return null
    let [lo, hi] = range ?? [Math.min(...v), Math.max(...v)]
    if (hi - lo < 2 && !range) { const m = (hi + lo) / 2; lo = m - 1; hi = m + 1 }
    return v.map((y, i): [number, number] => [(i / (v.length - 1)) * (w - 4) + 2, height * 0.68 - ((y - lo) / (hi - lo || 1)) * height * 0.56])
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [values, w, height])
  const id = `sp${color.slice(1)}`
  return (
    <div ref={ref} className="spark" style={{ height }} aria-hidden="true">
      {d && (
        <svg width={w} height={height}>
          <defs><linearGradient id={id} x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor={color} stopOpacity=".34" /><stop offset="1" stopColor={color} stopOpacity=".06" /></linearGradient></defs>
          {fill && <path d={`${line(d)}V${height}H${d[0][0]}Z`} fill={`url(#${id})`} />}
          <path d={line(d)} fill="none" stroke={color} strokeWidth="1.3" strokeLinejoin="round" />
          {dots && d.map(([x, y], i) => <circle key={i} cx={x} cy={y} r="1.2" fill={color} />)}
        </svg>
      )}
    </div>
  )
}

export interface Series { key: string; label: string; color: string; fill?: number; values: (number | null)[]; format: (v: number) => string; scale?: (v: number) => number }

/** Stretches of time without readings, longer than `gap`. */
export function findGaps(xs: number[], gap: number, from = -Infinity): [number, number][] {
  return xs.flatMap((x, i): [number, number][] => (i && x - xs[i - 1] > gap && xs[i - 1] >= from ? [[xs[i - 1], x]] : []))
}

/** Time chart with a shared crosshair. While the application was closed or the computer asleep there are no readings.
    Those stretches are shaded and crossed by a dashed line, so the curve stays whole without inventing values. */
export function TimeChart({ xs, series, from, to, xTicks, yTicks, grid = 'dash', summary, gap }: {
  xs: number[]; series: Series[]; from: number; to: number; xTicks: { at: number; label: string }[]; yTicks?: { at: number; label: string }[]
  grid?: 'dash' | 'axis'; summary: string; gap: number
}) {
  const [ref, { w, h }] = useSize<HTMLDivElement>()
  const [hover, setHover] = useState<number | null>(null)
  const big = useFit((s) => s.text)
  const left = yTicks ? Math.round(38 * big) : 0, bottom = xTicks.length ? Math.round(24 * big) : 4, top = 6, right = 2
  const W = Math.max(0, w - left - right), H = Math.max(0, h - bottom - top)
  const X = (x: number) => left + ((x - from) / (to - from || 1)) * W
  const Y = (v: number) => top + H - (Math.max(0, Math.min(100, v)) / 100) * H
  const paths = useMemo(() => {
    if (!W || !H) return []
    return series.map((s) => {
      const runs: [number, number][][] = []
      let cur: [number, number][] = []
      xs.forEach((x, i) => {
        const v = s.values[i]
        if (v == null || (i && x - xs[i - 1] > gap)) { if (cur.length) runs.push(cur); cur = [] }
        if (v != null && x >= from) cur.push([X(x), Y(s.scale ? s.scale(v) : v)])
      })
      if (cur.length) runs.push(cur)
      return runs
    })
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [xs, series, W, H, from, to])
  const dots = xs.length <= 40
  const gaps = findGaps(xs, gap, from)
  const [closed, setClosed] = useState<[number, number] | null>(null)
  const move = (e: React.PointerEvent) => {
    if (!xs.length) return
    const x = e.clientX - ref.current!.getBoundingClientRect().left
    const at = from + ((x - left) / (W || 1)) * (to - from)
    setClosed(gaps.find(([a, b]) => at > a + (b - a) * 0.08 && at < b - (b - a) * 0.08) ?? null)
    let best = 0
    xs.forEach((v, i) => { if (Math.abs(X(v) - x) < Math.abs(X(xs[best]) - x)) best = i })
    setHover(best)
  }
  const hx = closed ? X((closed[0] + closed[1]) / 2) : hover != null && xs[hover] != null ? X(xs[hover]) : null
  const hh = (ts: number) => clock(new Date(ts), false)
  return (
    <div ref={ref} className="chart" role="img" aria-label={summary} onPointerMove={move} onPointerLeave={() => { setHover(null); setClosed(null) }}>
      {W > 0 && H > 0 && (
        <svg width={w} height={h} aria-hidden="true">
          <defs>{series.map((s) => s.fill && <linearGradient key={s.key} id={`tc-${s.key}`} x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor={s.color} stopOpacity={s.fill} /><stop offset="1" stopColor={s.color} stopOpacity={s.fill * 0.12} /></linearGradient>)}</defs>
          <g className="ch-grid">
            {(yTicks ?? [0, 25, 50, 75, 100].map((at) => ({ at, label: '' }))).map((y) => <line key={y.at} x1={left} x2={left + W} y1={Y(y.at)} y2={Y(y.at)} className={y.at === 0 ? 'base' : ''} />)}
            {xTicks.map((x) => <line key={x.at} x1={X(x.at)} x2={X(x.at)} y1={top} y2={top + H} />)}
            {grid === 'axis' && <line x1={left} x2={left} y1={top} y2={top + H} className="base" />}
          </g>
          {gaps.map(([a, b]) => { const x = X(a), gw = X(b) - x; return <g key={a} className="ch-gap"><rect x={x} y={top} width={gw} height={H} />{gw > 96 * big && H > 60 && <text x={x + gw / 2} y={top + 14 * big} textAnchor="middle">{t('NEXUS was closed')}</text>}</g> })}
          {series.map((s, i) => (
            <g key={s.key}>
              {paths[i]?.slice(1).map((run, j) => { const a = paths[i][j].at(-1)!, b = run[0]; return <path key={`g${j}`} d={`M${a[0]} ${a[1]}L${b[0]} ${b[1]}`} fill="none" stroke={s.color} strokeWidth="1.2" strokeDasharray="2 5" strokeLinecap="round" opacity=".6" /> })}
              {paths[i]?.map((run, j) => (
                <g key={j}>
                  {s.fill && run.length > 1 && <path d={`${line(run)}V${top + H}H${run[0][0]}Z`} fill={`url(#tc-${s.key})`} />}
                  <path d={line(run)} fill="none" stroke={s.color} strokeWidth="1.35" strokeLinejoin="round" />
                  {(dots || run.length === 1) && run.map(([x, y], k) => <circle key={k} cx={x} cy={y} r="2.3" fill={s.color} />)}
                </g>
              ))}
            </g>
          ))}
          <g className="ch-text">
            {yTicks?.map((y) => <text key={y.at} x={left - 8} y={Y(y.at) + 4} textAnchor="end">{y.label}</text>)}
            {xTicks.map((x) => { const p = X(x.at), half = 19 * big, end = p + half > left + W, start = !yTicks && p - half < 0; return <text key={x.at} x={end ? left + W : start ? 0 : p} y={h - 4} textAnchor={end ? 'end' : start ? 'start' : 'middle'}>{x.label}</text> })}
          </g>
          {hx != null && !closed && <line x1={hx} x2={hx} y1={top} y2={top + H} className="ch-cross" />}
        </svg>
      )}
      {closed && hx != null && <div className="ch-tip" style={hx > w / 2 ? { right: Math.max(0, w - hx) } : { left: hx }}><b>{hh(closed[0])} – {hh(closed[1])}</b><span>{t('No readings')}</span><span>{t('NEXUS was closed or the computer was asleep.')}</span></div>}
      {!closed && hx != null && hover != null && (
        <div className="ch-tip" style={hx > w / 2 ? { right: w - hx + 10 } : { left: hx + 10 }}>
          <b>{hh(xs[hover])}</b>
          {series.map((s) => <span key={s.key}><i style={{ background: s.color }} />{s.label}<em>{s.values[hover] == null ? '—' : s.format(s.values[hover]!)}</em></span>)}
        </div>
      )}
    </div>
  )
}

/** Tick positions on round local clock times. */
export function timeTicks(from: number, to: number, hour12: boolean, max = 6): { at: number; label: string }[] {
  const min = 60_000
  const step = [1, 2, 5, 10, 15, 30, 60, 120, 240, 360, 720, 1440, 2880].map((m) => m * min).find((s) => (to - from) / s <= max) ?? 5760 * min
  const off = new Date(from).getTimezoneOffset() * min
  const out = []
  for (let x = Math.ceil((from - off) / step) * step + off; x <= to; x += step) {
    const d = new Date(x), h = d.getHours(), m = d.getMinutes()
    const label = step >= 1440 * min ? `${d.getDate()}/${d.getMonth() + 1}`
      : hour12 ? `${h % 12 || 12}${m || step < 60 * min ? `:${String(m).padStart(2, '0')}` : ''}${step < 60 * min ? '' : h < 12 ? 'AM' : 'PM'}`
      : `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`
    out.push({ at: x, label })
  }
  return out
}
