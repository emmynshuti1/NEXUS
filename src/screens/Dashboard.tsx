import { Fragment, useEffect, useMemo, useRef, useState } from 'react'
import { Gauge, Spark, TimeChart, timeTicks, TONES } from '../components/charts'
import { Board } from '../components/Board'
import { Composer } from '../components/Composer'
import { Feed } from '../components/feeds'
import { Globe } from '../components/Globe'
import { greeting } from '../components/Extras'
import { Icon } from '../components/Icon'
import { HealthCard, NotesCard, RemindersCard, useRows } from '../components/Cards'
import { Button, CardMenu, cx, Empty, IconButton, Panel, Select, Tile, useSize } from '../components/ui'
import { CARDS, useCards } from '../lib/cards'
import { DEFAULT_ROWS, heights, useArranged, widths, wrap } from '../lib/layout'
import { useFit } from '../lib/fit'
import { hm, pct, rate, startOfDay, when } from '../lib/format'
import { QUICK } from '../lib/commands'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Point, Task } from '../lib/types'
import { statusOf } from '../lib/status'
import { useApp } from '../store/app'
import { tint } from '../lib/theme'

function Hero() {
  const { version, online, ai, go, open, settings } = useApp()
  const [ref, { w, h }] = useSize<HTMLDivElement>()
  // The line beside the state moves with the pictures of the globe. An animation of its own would redraw the window 60 times a second.
  const signal = useRef<SVGPathElement>(null)
  const beat = (time: number) => { const k = (time % 4) / 4, p = signal.current; if (p) { p.style.strokeDashoffset = String(k < 0.45 ? 100 - k / 0.0045 : 0); p.style.opacity = String(k < 0.8 ? 1 : 1 - (k - 0.8) * 3.75) } }
  const ready = ai.state === 'online' || (ai.state === 'unknown' && !ai.local)
  const st = statusOf(online, ai)
  const text = !online ? t('NEXUS is offline and monitoring your system. Local models still work.')
    : ai.state === 'none' ? t('NEXUS is monitoring your system. Set up an AI model to start talking.')
    : ai.state === 'busy' ? t('NEXUS is monitoring your system. The AI provider is overloaded for a moment and is checked again automatically.')
    : ready ? t('NEXUS is online and monitoring your system. Ready to help, answer, and get things done.')
    : t('NEXUS is monitoring your system. The AI model will start when you ask something.')
  return (
    <section data-card="hero" className="hero panel f-dash dark" aria-labelledby="hero-h">
      <div ref={ref} className="hero-in">
        <Globe cx={0.634} cy={0.5636} r={0.476} onFrame={beat} />
        {w > 0 && (
          <svg className="hero-frame" width={w} height={h} fill="none" aria-hidden="true">
            <path d={`M10 ${h * 0.71}V37L17 27.500H${w - 25}l8 7.500V${h - 23}l-8 8H17l-7-8V${h * 0.71}`} stroke={tint('#154a7c')} strokeWidth="1" opacity=".55" />
            <path d={`M10 50V37L17 27.500H31M${w - 38} 27.500h13l8 7.500v13M${w - 17} ${h - 42}V${h - 23}l-8 8h-24M10 ${h - 36}v13l7 8h20M8 ${h * 0.715}v44`} stroke={tint('#4db4f5')} strokeWidth="1.6" />
          </svg>
        )}
        <div className="hero-tx">
          <h1 id="hero-h">{settings.userName ? `${greeting()}, ${settings.userName}` : t('YOUR AI COMMAND CENTER')}</h1>
          <p>{text}</p>
          {ai.state === 'none' && <button type="button" className="hero-cta" onClick={() => go('settings', 'local')}>{t('Set up a model')}<Icon name="chevronRight" size={13} stroke={2} /></button>}
        </div>
        <button type="button" className={cx('hero-state', !st.ok && 'off')} title={t('Connection')} data-tip={st.tip} onClick={() => open({ kind: 'status' })}>
          <i className="dot" /><span>{!online ? t('SYSTEM OFFLINE') : st.ok ? t('SYSTEM ONLINE') : st.word.toUpperCase()}</span>
          <svg className="signal" width="82" height="22" viewBox="0 0 82 22" aria-hidden="true"><path ref={signal} pathLength="100" d="M0 12H27L33 4.500 39 12l5-1.500 5 1.500 5 7 5-8.500 6-5 6 6.500H82" /></svg>
        </button>
        <div className="hero-core" aria-hidden="true"><b>NEXUS</b><span>AI CORE</span><small>v{version}</small></div>
      </div>
      <CardMenu id="hero" />
    </section>
  )
}

function Card({ id, tone, icon, title, value, sub, history }: { id: string; tone: keyof typeof TONES; icon: string; title: string; value: number | null; sub: string; history: (number | null)[] }) {
  // Before the first reading arrives nothing is known, which is different from not available.
  const waiting = useApp((s) => !s.snap)
  return (
    <section data-card={id} className={cx('card panel f-dash', tone)} aria-label={title}>
      <header title={title} data-tip={t(CARDS[id].tip)}><span className="card-ic"><Icon name={icon} size={26} /></span><h2>{title}</h2></header>
      <Gauge value={value} tone={tone} label={title} sub={waiting ? t('Loading') : sub} waiting={waiting} />
      <Spark values={history} color={{ cpu: '#1a86e0', memory: '#1fc296', storage: '#7b4df0', battery: '#35c98a' }[tone]} dots={history.length < 30} height={36} />
      <CardMenu id={id} />
    </section>
  )
}

/** The notched outline of the mission timeline, recomputed from the real panel sizes. */
function Notch({ w, h, tab, drop }: { w: number; h: number; tab: number; drop: number }) {
  const c = 6.5, a = 0.7, R = w - 0.7, B = h - 0.7
  const d = `M${a} ${c + a}L${c + a} ${a}H${tab - c}L${tab} ${c + a}V${drop - 5}l5 5H${R - c}L${R} ${drop + c}V${B - c}L${R - c} ${B}H${c + a}L${a} ${B - c}Z`
  return (
    <svg className="notch" width={w} height={h} aria-hidden="true">
      <path d={d} fill={tint('#000f21')} fillOpacity=".93" stroke={tint('#2470b0')} strokeWidth="1.3" className="glow-path" />
      <path d={`M${a} 19V${c + a}L${c + a} ${a}H18M${tab - 17} ${a}H${tab - c}L${tab} ${c + a}V${drop - 16}M${R - 17} ${drop}h${17 - c}L${R} ${drop + c}V${drop + 18}M${R} ${B - 18}V${B - c}L${R - c} ${B}H${R - 17}M${a} ${B - 18}V${B - c}L${c + a} ${B}H18`} fill="none" stroke={tint('#4a9fdc')} strokeWidth="1.5" />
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
  const tab = feedW ? w - feedW - 14 : w
  return (
    <section data-card="timeline" ref={ref} className="timeline" aria-labelledby="tl-h">
      {w > 0 && <Notch w={w} h={h} tab={feedW ? tab : w - 0.7} drop={feedW ? 51 : 0.7} />}
      <header style={{ width: feedW ? tab : '100%' }}>
        <h2 id="tl-h" title={t('MISSION TIMELINE')} data-tip={t(CARDS.timeline.tip)}>{t('MISSION TIMELINE')}</h2>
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
      <div className="tl-menu" style={{ left: feedW ? tab - 26 : undefined }}><CardMenu id="timeline" /></div>
    </section>
  )
}

const LEGEND = [
  { key: 'cpu', label: 'CPU', icon: 'ringCpu', color: '#2a9df4', tip: 'How busy the processor is right now.' }, { key: 'mem', label: 'Memory', icon: 'ringMem', color: '#17d9a3', tip: 'How much working memory is in use right now.' },
  { key: 'disk', label: 'Disk', icon: 'ringDisk', color: '#2aa4ec', tip: 'Space used on the drives. The line in the chart shows how busy the disk is, which is something else.' }, { key: 'net', label: 'Network', icon: 'ringNet', color: '#8b4dff', tip: 'Data sent and received per second. The line is drawn against the busiest moment in view.' },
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
    <Panel card="monitor" className="mon" title={t('SYSTEM MONITOR')} icon={<button type="button" className="mon-ic" aria-label={t('Open System')} onClick={() => go('system')}><Icon name="trefoil" size={22} /></button>}>
      <div className="mon-in">
        <TimeChart xs={data.map((p) => p.ts)} series={series} from={from} to={to} gap={Math.max(30 * 60_000, (to - from) / 10)} xTicks={timeTicks(from, to, settings.hour12)}
          summary={t('Resource history. CPU now {cpu}, memory {mem}, disk {disk}, network {net}.', val)} />
        <ul className="mon-key">
          {LEGEND.map((l) => <li key={l.key} title={t(l.label)} data-tip={t(l.tip)}><span style={{ color: l.color }}><Icon name={l.icon} size={19} /></span>{t(l.label)}<b>{val[l.key]}</b></li>)}
        </ul>
      </div>
    </Panel>
  )
}

function QuickCommands() {
  const { open, settings } = useApp()
  const right = <><IconButton icon="edit" size={14} className="mini" label={t('Choose quick commands')} onClick={() => open({ kind: 'quickCommands' })} /><button type="button" className="link" onClick={() => open({ kind: 'workspace', tab: 'tasks' })}>{t('View All')}</button></>
  const ids = settings.quickCommands.filter((x) => QUICK[x])
  return (
    <Panel card="quick" title={t('QUICK COMMANDS')} right={right} className={cx('quick', ids.length > 6 && 'many')}>
      <div className="tiles two">{ids.map((x) => <Tile key={x} icon={QUICK[x].icon} label={t(QUICK[x].label)} tip={t(QUICK[x].tip)} onClick={QUICK[x].run} />)}</div>
    </Panel>
  )
}

function Recent() {
  const { conversations, active, select, go, open } = useApp()
  const [ref, n] = useRows(40, 2, 12, 0, 35)
  const list = conversations.slice(0, n)
  return (
    <Panel card="recent" title={t('RECENT CONVERSATIONS')} className="recent" right={<button type="button" className="link" onClick={() => open({ kind: 'conversations' })}>{t('View All')}</button>}>
      <div ref={ref} className="recent-in">{conversations.length > 0 && <ul style={{ '--n': Math.max(list.length, Math.min(4, n)) } as React.CSSProperties}>
        {list.map((c) => (
          <li key={c.id} className={cx(c.id === active && 'on')}>
            <button type="button" onClick={() => { void select(c.id); go('assistant') }}>
              <span className="conv-ic"><Icon name="chat" size={20} /></span><span className="conv-tx"><b>{c.title}</b><small>{when(c.updatedAt)}</small></span><Icon name="chevronRight" size={17} stroke={1.8} />
            </button>
          </li>
        ))}
      </ul>}
      {!conversations.length && <Empty icon="chat" title={t('No conversations yet')}>{t('Ask NEXUS anything below to start one.')}</Empty>}</div>
    </Panel>
  )
}

/** Widths of the second row. The timeline takes a little more than its share when its title needs it for larger text. */
export function midRow(w: number, gauges: number, text: number, wanted: boolean): { notch: boolean; share: string } {
  const feed = (w - 15) * 0.2981, free = w - 1 - gauges * 12.5
  const own = gauges ? free * (627 / (627 + 176 + (gauges - 1) * 168)) : free
  const need = feed + 14 + 205 * text
  if (!wanted || !w) return { notch: false, share: '627fr' }
  if (own >= need) return { notch: true, share: '627fr' }
  // Below this width the title of a gauge no longer fits.
  return gauges && (free - need) / gauges >= 150 * text ? { notch: true, share: `${Math.ceil(need)}px` } : { notch: false, share: '627fr' }
}

export function Dashboard() {
  const { snap, recent, open } = useApp()
  const [row, { w, h: room }] = useSize<HTMLDivElement>()
  const { grow, text: letters } = useFit(), icons = useApp((s) => s.settings.iconScale ?? 1), text = Math.max(letters, 1 + (icons - 1) * 0.3)
  const get = useCards()
  const stacked = w > 0 && w < 1080 * grow
  const { rows: wished, own, sizes } = useArranged('dashboard'), placed = own && !stacked ? wrap(wished, w, grow) : wished
  const at = (n: number) => (own ? [] : placed.find((r) => DEFAULT_ROWS.dashboard![n].includes(r[0])) ?? [])
  const top = at(0), mid = at(1), low = at(2), more = at(3)
  const has = (x: string) => [...top, ...mid, ...low, ...more].includes(x)
  const gauges = mid.filter((x) => x !== 'timeline')
  // The feed reaches into the outline of the timeline, as long as the title of the timeline still fits beside it.
  const { notch, share } = midRow(w, gauges.length, text, has('timeline') && top.length === 2 && !stacked)
  const feedW = notch ? (w - 15) * 0.2981 : 0
  const cols = (ids: string[], fr: Record<string, string>) => ids.map((x) => `${/px$/.test(fr[x] ?? '') ? fr[x] : `minmax(0, ${fr[x] ?? '1fr'})`}`).join(' ')
  const min = (px: number, fr: number) => `minmax(${Math.round(px * grow)}px, ${fr}fr)`
  const rows = [top.length && min(238, 291), mid.length && min(Math.max(224, 150 + 74 * icons), 232), low.length && min(Math.max(214, 82 + 132 * icons), 225), more.length && min(186, 215)].filter(Boolean).join(' ')
  const pick = (f: (s: (typeof recent)[number]) => number | null) => recent.slice(-24).map(f)
  const b = snap?.battery ?? null
  const show = (id: string, feed = 0): React.ReactNode => (({
    hero: () => <Hero />, feed: () => <Feed />,
    cpu: () => <Card id="cpu" tone="cpu" icon="cpu" title="CPU" value={snap?.cpu ?? null} sub={t('Usage')} history={pick((s) => s.cpu)} />,
    memory: () => <Card id="memory" tone="memory" icon="memory" title={t('MEMORY')} value={snap?.mem ?? null} sub={t('Usage')} history={pick((s) => s.mem)} />,
    storage: () => <Card id="storage" tone="storage" icon="storage" title={t('STORAGE')} value={snap?.disk ?? null} sub={t('Usage')} history={pick((s) => s.disk)} />,
    battery: () => <Card id="battery" tone="battery" icon="battery" title={t('BATTERY')} value={b?.percent ?? null} sub={b ? (b.charging ? t('Charging') : b.plugged ? t('Plugged in') : t('On battery')) : t('No battery')} history={pick((s) => s.battery?.percent ?? null)} />,
    timeline: () => <Timeline feedW={feed} />, monitor: () => <Monitor />, quick: () => <QuickCommands />, recent: () => <Recent />,
    reminders: () => <RemindersCard />, notes: () => <NotesCard />, healthCard: () => <HealthCard />,
  }) as Record<string, () => React.ReactNode>)[id]?.()
  const draw = (ids: string[], feed = 0) => ids.map((id) => <Fragment key={id}>{show(id, feed)}</Fragment>)
  // Rows made by the user. Every card brings the height and the share of the width it has in the design.
  const tall = (id: string) => (['hero', 'feed'].includes(id) ? [238, 291] : ['cpu', 'memory', 'storage', 'battery', 'timeline'].includes(id) ? [Math.max(224, 150 + 74 * icons), 232] : ['reminders', 'notes', 'healthCard'].includes(id) ? [186, 215] : [Math.max(214, 82 + 132 * icons), 225])
  const wide: Record<string, number> = { hero: 942, feed: 400, cpu: 176, memory: 168, storage: 168, battery: 168, timeline: 627, monitor: 529, quick: 395, recent: 406, reminders: 440, notes: 440, healthCard: 440 }
  const ownRows = own ? heights(placed, placed.map((r) => ({ least: Math.max(...r.map((x) => tall(x)[0])) * grow, share: Math.max(...r.map((x) => tall(x)[1])) })), sizes, room - 14 * (placed.length - 1)) : ''
  return (
    <Board screen="dashboard" className="dash" show={show}>
      <div ref={row} className={cx('dash-grid', stacked && 'stacked', notch && 'notched', own && 'own')} style={stacked ? undefined : { gridTemplateRows: own ? ownRows : rows }}>
        {own && placed.map((r) => <div key={r.join()} className="low" style={{ '--n': r.length, '--cols': widths(r, wide, sizes).map((x) => `minmax(0, ${x}fr)`).join(' ') } as React.CSSProperties}>{draw(r)}</div>)}
        {top.length > 0 && <div className="top" style={{ '--cols': cols(top, { hero: '942fr', feed: '400fr' }) } as React.CSSProperties}>{draw(top)}</div>}
        {mid.length > 0 && <div className="cards" style={{ '--n': gauges.length, '--cols': cols(mid, { cpu: '176fr', memory: '168fr', storage: '168fr', battery: '168fr', timeline: share }) } as React.CSSProperties}>{draw(mid, feedW)}</div>}
        {low.length > 0 && <div className="low" style={{ '--cols': cols(low, { monitor: '529fr', quick: '395fr', recent: '406fr' }) } as React.CSSProperties}>{draw(low)}</div>}
        {more.length > 0 && <div className="low more-row" style={{ '--cols': cols(more, {}) } as React.CSSProperties}>{draw(more)}</div>}
        {!placed.length && <Empty icon="eyeOff" title={t('All cards are hidden')}><Button onClick={() => open({ kind: 'cards', screen: 'dashboard' })}>{t('Choose cards…')}</Button></Empty>}
      </div>
      {get('dashComposer') !== 'off' && <Composer variant="dashboard" />}
    </Board>
  )
}
