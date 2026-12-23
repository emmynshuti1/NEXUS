import { useEffect, useMemo, useState } from 'react'
import { Gauge, Spark, TimeChart, timeTicks, TONES } from '../components/charts'
import { Composer } from '../components/Composer'
import { Feed } from '../components/feeds'
import { Globe } from '../components/Globe'
import { Icon } from '../components/Icon'
import { cx, Empty, Panel, Select, Tile, useSize } from '../components/ui'
import { hm, pct, rate, startOfDay, when } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Point, Task } from '../lib/types'
import { useApp } from '../store/app'

function Hero() {
  const { version, online, ai, go } = useApp()
  const [ref, { w, h }] = useSize<HTMLDivElement>()
  const ready = ai.state === 'online'
  const text = !online ? t('NEXUS is offline and monitoring your system. Local models still work.')
    : ai.state === 'none' ? t('NEXUS is monitoring your system. Set up an AI model to start talking.')
    : ready ? t('NEXUS is online and monitoring your system. Ready to help, answer, and get things done.')
    : t('NEXUS is monitoring your system. The AI model will start when you ask something.')
  return (
    <section className="hero panel f-dash" aria-labelledby="hero-h">
      <div ref={ref} className="hero-in">
        <Globe cx={0.634} cy={0.5636} r={0.476} />
        {w > 0 && (
          <svg className="hero-frame" width={w} height={h} fill="none" aria-hidden="true">
            <path d={`M10 ${h * 0.71}V37L17 27.500H${w - 25}l8 7.500V${h - 23}l-8 8H17l-7-8V${h * 0.71}`} stroke="#154a7c" strokeWidth="1" opacity=".55" />
            <path d={`M10 50V37L17 27.500H31M${w - 38} 27.500h13l8 7.500v13M${w - 17} ${h - 42}V${h - 23}l-8 8h-24M10 ${h - 36}v13l7 8h20M8 ${h * 0.715}v44`} stroke="#4db4f5" strokeWidth="1.6" />
          </svg>
        )}
        <div className="hero-tx">
          <h1 id="hero-h">{t('YOUR AI COMMAND CENTER')}</h1>
          <p>{text}</p>
          {ai.state === 'none' && <button type="button" className="hero-cta" onClick={() => go('settings', 'local')}>{t('Set up a model')}<Icon name="chevronRight" size={13} stroke={2} /></button>}
        </div>
        <div className={cx('hero-state', !online && 'off')} role="status">
          <i className="dot" />{online ? t('SYSTEM ONLINE') : t('SYSTEM OFFLINE')}
          <svg className="signal" width="82" height="22" viewBox="0 0 82 22" aria-hidden="true"><path pathLength="100" d="M0 12H27L33 4.500 39 12l5-1.500 5 1.500 5 7 5-8.500 6-5 6 6.500H82" /></svg>
        </div>
        <div className="hero-core" aria-hidden="true"><b>NEXUS</b><span>AI CORE</span><small>v{version}</small></div>
      </div>
    </section>
  )
}

function Card({ tone, icon, title, value, sub, history }: { tone: keyof typeof TONES; icon: string; title: string; value: number | null; sub: string; history: (number | null)[] }) {
  // Before the first reading arrives nothing is known, which is different from not available.
  const waiting = useApp((s) => !s.snap)
  return (
    <section className={cx('card panel f-dash', tone)} aria-label={title}>
      <header><span className="card-ic"><Icon name={icon} size={26} /></span><h2>{title}</h2></header>
      <Gauge value={value} tone={tone} label={title} sub={waiting ? t('Loading') : sub} waiting={waiting} />
      <Spark values={history} color={{ cpu: '#1a86e0', memory: '#1fc296', storage: '#7b4df0', battery: '#35c98a' }[tone]} dots={history.length < 30} height={36} />
    </section>
  )
}

/** The notched outline of the mission timeline, recomputed from the real panel sizes. */
function Notch({ w, h, tab, drop }: { w: number; h: number; tab: number; drop: number }) {
  const c = 6.5, a = 0.7, R = w - 0.7, B = h - 0.7
  const d = `M${a} ${c + a}L${c + a} ${a}H${tab - c}L${tab} ${c + a}V${drop - 5}l5 5H${R - c}L${R} ${drop + c}V${B - c}L${R - c} ${B}H${c + a}L${a} ${B - c}Z`
  return (
    <svg className="notch" width={w} height={h} aria-hidden="true">
      <path d={d} fill="#000f21" fillOpacity=".93" stroke="#2470b0" strokeWidth="1.3" className="glow-path" />
      <path d={`M${a} 19V${c + a}L${c + a} ${a}H18M${tab - 17} ${a}H${tab - c}L${tab} ${c + a}V${drop - 16}M${R - 17} ${drop}h${17 - c}L${R} ${drop + c}V${drop + 18}M${R} ${B - 18}V${B - c}L${R - c} ${B}H${R - 17}M${a} ${B - 18}V${B - c}L${c + a} ${B}H18`} fill="none" stroke="#4a9fdc" strokeWidth="1.5" />
    </svg>
  )
}

const DONE: Record<Task['status'], string> = { completed: 'Completed', running: 'Running', pending: 'Pending', failed: 'Failed', cancelled: 'Cancelled' }

function Timeline({ feedW }: { feedW: number }) {
  const { tasks, open } = useApp()
  const [range, setRange] = useState<'today' | 'yesterday' | 'week' | 'all'>('today')
  const [ref, { w, h }] = useSize<HTMLElement>()
  const today = startOfDay(Date.now()), day = 86_400_000
  const [from, to] = { today: [today, Infinity], yesterday: [today - day, today], week: [today - 6 * day, Infinity], all: [0, Infinity] }[range]
  const at = (x: Task) => x.finishedAt ?? x.dueAt ?? x.createdAt
  const list = tasks.filter((x) => (at(x) >= from && at(x) < to) || (range === 'today' && (x.status === 'pending' || x.status === 'running')))
  const tab = feedW ? Math.max(200, w - feedW - 14) : w
  return (
    <section ref={ref} className="timeline" aria-labelledby="tl-h">
      {w > 0 && <Notch w={w} h={h} tab={feedW ? tab : w - 0.7} drop={feedW ? 51 : 0.7} />}
      <header style={{ width: feedW ? tab : '100%' }}>
        <h2 id="tl-h">{t('MISSION TIMELINE')}</h2>
        <Select className="ghost" value={range} onChange={setRange} label={t('Timeline range')} options={[['today', t('Today')], ['yesterday', t('Yesterday')], ['week', t('7 days')], ['all', t('All')]]} />
      </header>
      <ol>
        {list.slice(0, 30).map((x) => (
          <li key={x.id} className={x.status}>
            <button type="button" onClick={() => open({ kind: 'workspace', tab: 'tasks' })} title={x.detail || x.title}>
              <time>{hm(at(x))}</time>
              <span className="node" aria-hidden="true">{x.status === 'completed' ? <Icon name="check" size={9} stroke={3.4} /> : <i />}</span>
              <span className="tl-tx">{x.title}</span><em>{t(DONE[x.status])}</em>
            </button>
          </li>
        ))}
      </ol>
      {!list.length && <div className="tl-none">{t('Nothing planned.')} <button type="button" className="link" onClick={() => open({ kind: 'task' })}>{t('Start a task')}</button></div>}
    </section>
  )
}

const LEGEND = [
  { key: 'cpu', label: 'CPU', icon: 'ringCpu', color: '#2a9df4' }, { key: 'mem', label: 'Memory', icon: 'ringMem', color: '#17d9a3' },
  { key: 'disk', label: 'Disk', icon: 'ringDisk', color: '#2aa4ec' }, { key: 'net', label: 'Network', icon: 'ringNet', color: '#8b4dff' },
] as const

function Monitor() {
  const { snap, settings, go } = useApp()
  const [pts, set] = useState<Point[]>([])
  const minute = Math.floor((snap?.ts ?? 0) / 60_000)
  useEffect(() => { void call<Point[]>('metrics_history', { minutes: 1440, buckets: 96 }).then(set).catch(() => {}) }, [minute])
  const { data, from, to, max } = useMemo(() => {
    const now = snap?.ts ?? Date.now()
    const recent = pts.length >= 2 ? pts : useApp.getState().recent.map((s): Point => ({ ts: s.ts, cpu: s.cpu, mem: s.mem, disk: s.disk, diskActive: s.diskActive, net: s.netDown + s.netUp }))
    const start = recent[0]?.ts ?? now - 600_000
    return { data: recent, from: start, to: Math.max(now, start + 120_000), max: Math.max(1048576, ...recent.map((p) => p.net)) }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pts, minute])
  const series = useMemo(() => [
    { key: 'mem', label: t('Memory'), color: '#17d9a3', fill: 0.22, values: data.map((p) => p.mem), format: pct },
    { key: 'disk', label: t('Disk activity'), color: '#1fa9d9', fill: 0.1, values: data.map((p) => p.diskActive ?? p.disk), format: pct },
    { key: 'cpu', label: 'CPU', color: '#2186e8', fill: 0.1, values: data.map((p) => p.cpu), format: pct },
    // Network has no natural maximum, so it is drawn against the busiest moment in view and labelled in real units.
    { key: 'net', label: t('Network'), color: '#7c3df0', fill: 0.12, values: data.map((p) => p.net), format: rate, scale: (v: number) => (v / max) * 60 },
  ], [data, max])
  const val: Record<string, string> = { cpu: pct(snap?.cpu), mem: pct(snap?.mem), disk: pct(snap?.disk), net: snap ? rate(snap.netDown + snap.netUp) : '—' }
  return (
    <Panel className="mon" title={t('SYSTEM MONITOR')} icon={<button type="button" className="mon-ic" aria-label={t('Open System')} onClick={() => go('system')}><Icon name="trefoil" size={22} /></button>}>
      <div className="mon-in">
        <TimeChart xs={data.map((p) => p.ts)} series={series} from={from} to={to} gap={Math.max(30 * 60_000, (to - from) / 10)} xTicks={timeTicks(from, to, settings.hour12)}
          summary={t('Resource history. CPU now {cpu}, memory {mem}, disk {disk}, network {net}.', val)} />
        <ul className="mon-key">
          {LEGEND.map((l) => <li key={l.key} title={l.key === 'disk' ? t('Space used. The chart shows disk activity.') : undefined}><span style={{ color: l.color }}><Icon name={l.icon} size={19} /></span>{t(l.label)}<b>{val[l.key]}</b></li>)}
        </ul>
      </div>
    </Panel>
  )
}

function QuickCommands() {
  const { open } = useApp()
  const all = <button type="button" className="link" onClick={() => open({ kind: 'workspace', tab: 'tasks' })}>{t('View All')}</button>
  return (
    <Panel title={t('QUICK COMMANDS')} right={all} className="quick">
      <div className="tiles two">
        <Tile icon="play" label={t('Start New Task')} onClick={() => open({ kind: 'task' })} />
        <Tile icon="calendar" label={t('Open Calendar')} onClick={() => open({ kind: 'calendar' })} />
        <Tile icon="monitor" label={t('System Info')} onClick={() => open({ kind: 'info' })} />
        <Tile icon="download" label={t('Check Updates')} onClick={() => open({ kind: 'updates' })} />
        <Tile icon="trash" label={t('Clear Data')} onClick={() => open({ kind: 'clearData' })} />
        <Tile icon="bolt" label={t('Run Workflow')} onClick={() => open({ kind: 'workspace', tab: 'workflows' })} />
      </div>
    </Panel>
  )
}

function Recent() {
  const { conversations, active, select, go, open } = useApp()
  return (
    <Panel title={t('RECENT CONVERSATIONS')} className="recent" right={<button type="button" className="link" onClick={() => open({ kind: 'conversations' })}>{t('View All')}</button>}>
      {conversations.length > 0 && <ul>
        {conversations.slice(0, 4).map((c) => (
          <li key={c.id} className={cx(c.id === active && 'on')}>
            <button type="button" onClick={() => { void select(c.id); go('assistant') }}>
              <span className="conv-ic"><Icon name="chat" size={20} /></span><span className="conv-tx"><b>{c.title}</b><small>{when(c.updatedAt)}</small></span><Icon name="chevronRight" size={17} stroke={1.8} />
            </button>
          </li>
        ))}
      </ul>}
      {!conversations.length && <Empty icon="chat" title={t('No conversations yet')}>{t('Ask NEXUS anything below to start one.')}</Empty>}
    </Panel>
  )
}

export function Dashboard() {
  const { snap, recent } = useApp()
  const [row, { w }] = useSize<HTMLDivElement>()
  const stacked = w > 0 && w < 1080
  const feedW = stacked ? 0 : (w - 15) * 0.2981
  const pick = (f: (s: (typeof recent)[number]) => number | null) => recent.slice(-24).map(f)
  const b = snap?.battery ?? null
  return (
    <div className="dash">
      <div ref={row} className={cx('dash-grid', stacked && 'stacked')}>
        <Hero />
        <Feed />
        <div className="cards">
          <Card tone="cpu" icon="cpu" title="CPU" value={snap?.cpu ?? null} sub={t('Usage')} history={pick((s) => s.cpu)} />
          <Card tone="memory" icon="memory" title={t('MEMORY')} value={snap?.mem ?? null} sub={t('Usage')} history={pick((s) => s.mem)} />
          <Card tone="storage" icon="storage" title={t('STORAGE')} value={snap?.disk ?? null} sub={t('Usage')} history={pick((s) => s.disk)} />
          <Card tone="battery" icon="battery" title={t('BATTERY')} value={b?.percent ?? null} sub={b ? (b.charging ? t('Charging') : b.plugged ? t('Plugged in') : t('On battery')) : t('No battery')} history={pick((s) => s.battery?.percent ?? null)} />
          <Timeline feedW={feedW} />
        </div>
        <div className="low"><Monitor /><QuickCommands /><Recent /></div>
      </div>
      <Composer variant="dashboard" />
    </div>
  )
}
