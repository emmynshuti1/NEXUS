import { useEffect, useMemo, useState } from 'react'
import { Gauge, Spark, TimeChart, timeTicks, TONES } from '../components/charts'
import { LogLines } from '../components/feeds'
import { Emblem, Icon } from '../components/Icon'
import { DrivesCard, ProgramsCard, useRows } from '../components/Cards'
import { CARDS, useCards, visible } from '../lib/cards'
import { useFit } from '../lib/fit'
import { Bar, Button, CardMenu, cx, Empty, Panel, Select, Tile, useSize } from '../components/ui'
import { bytes, duration, pct, rate, temp } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { ActivityEvent, Hardware, Point } from '../lib/types'
import { onChanged, useApp } from '../store/app'
import { tint } from '../lib/theme'

let cached: Hardware | null = null
/** Hardware rarely changes while the app is open. Only the address is refreshed when the network does. */
export function useHardware(): Hardware | null {
  const [h, set] = useState(cached)
  const online = useApp((s) => s.online)
  useEffect(() => { void call<Hardware>('hardware_info').then((x) => { cached = x; set(x) }).catch(() => {}) }, [online])
  return h
}

const gb = (n: number) => bytes(n)

function Big({ tone, icon, value, label, detail, history, tip }: { tip: string; tone: keyof typeof TONES; icon: string; value: number | null; label: string; detail: React.ReactNode; history: (number | null)[] }) {
  const waiting = useApp((s) => !s.snap)
  return (
    <div className={cx('big-cell', tone)}>
      <span className="big-ic" title={label} data-tip={tip}><Icon name={icon} size={24} stroke={1.9} /></span>
      <Gauge big value={value} tone={tone} label={label} sub={label} waiting={waiting} />
      <div className="big-detail">{detail}</div>
      <Spark values={history} color={tone === 'cpu' ? '#2aa9f5' : tone === 'storage' ? '#a06bff' : '#25d3a0'} dots={history.length < 34} height={30} />
    </div>
  )
}

function Stat({ icon, label, value, muted, tip }: { icon: string; label: string; value: string; muted?: boolean; tip: string }) {
  return <li title={label} data-tip={tip}><span className="stat-ic"><Icon name={icon} size={24} stroke={1.9} /></span><span><small>{label}</small><b className={cx(muted && 'na')}>{value}</b></span></li>
}

function useHistory(minutes: number, buckets: number) {
  const ts = useApp((s) => s.snap?.ts ?? 0)
  const tick = minutes <= 5 ? ts : Math.floor(ts / 60_000)
  const [p, set] = useState<Point[]>([])
  useEffect(() => { void call<Point[]>('metrics_history', { minutes, buckets }).then(set).catch(() => {}) }, [minutes, buckets, tick])
  return p
}

const Y = [0, 25, 50, 75, 100].map((at) => ({ at, label: `${at}%` }))

function MiniChart() {
  const { recent } = useApp()
  const r = recent.slice(-40)
  const series = useMemo(() => [
    { key: 'm2', label: t('Memory'), color: '#19cfe0', fill: 0.3, values: r.map((s) => s.mem), format: pct },
    { key: 'c2', label: 'CPU', color: '#2488f0', fill: 0.38, values: r.map((s) => s.cpu), format: pct },
    // eslint-disable-next-line react-hooks/exhaustive-deps
  ], [recent])
  const from = r[0]?.ts ?? 0, to = r.at(-1)?.ts ?? 1
  return <TimeChart grid="axis" xs={r.map((s) => s.ts)} series={series} from={from} to={to} gap={60_000} xTicks={[]} yTicks={[0, 30, 60, 90].map((at) => ({ at, label: String(at) }))} summary={t('Processor and memory over the last minutes')} />
}

function ActivityChart() {
  const { snap, settings } = useApp()
  const [range, setRange] = useState<'5' | '60' | '360' | '1440' | '10080'>('1440')
  const pts = useHistory(+range, 72)
  const to = snap?.ts ?? Date.now()
  const span = +range * 60_000
  const from = range === '5' ? to - span : Math.max(to - span, Math.min(pts[0]?.ts ?? to - span, to - 600_000))
  const series = useMemo(() => [
    { key: 'cpu3', label: 'CPU', color: '#1cd3f0', fill: 0.16, values: pts.map((p) => p.cpu), format: pct },
    { key: 'mem3', label: t('Memory'), color: '#8a63f5', fill: 0.3, values: pts.map((p) => p.mem), format: pct },
  ], [pts])
  const right = <Select className="ghost range" value={range} onChange={setRange} label={t('History range')} options={[['5', t('5 min')], ['60', t('1 hour')], ['360', t('6 hours')], ['1440', t('24 hours')], ['10080', t('7 days')]]} />
  return (
    <Panel frame="main" card="history" className="sys-act" title={t('SYSTEM ACTIVITY')} icon={<span className="head-orb"><Icon name="pulse" size={22} /></span>} right={right}>
      <div className="sys-act-in">
        <TimeChart grid="axis" xs={pts.map((p) => p.ts)} series={series} from={from} to={to} gap={Math.max(180_000, (span / 72) * 4)} xTicks={timeTicks(from, to, settings.hour12)} yTicks={Y}
          summary={t('System activity. CPU {cpu}, memory {mem}.', { cpu: pct(snap?.cpu), mem: pct(snap?.mem) })} />
        <ul className="legend"><li><i style={{ background: '#1cd3f0' }} />CPU<b>{pct(snap?.cpu)}</b></li><li><i style={{ background: '#8a63f5' }} />{t('Memory')}<b>{pct(snap?.mem)}</b></li></ul>
      </div>
    </Panel>
  )
}

export function useLogs(limit: number, category?: string) {
  const [l, set] = useState<ActivityEvent[]>([])
  const newest = useApp((s) => s.events[0]?.id ?? 0)
  useEffect(() => {
    const load = () => void call<ActivityEvent[]>('activity_list', { query: { limit: limit * 3, category } }).then((e) => set(e.filter((x) => x.source !== 'user').slice(0, limit))).catch(() => {})
    load()
    return onChanged(['activity'], load)
  }, [limit, category, newest])
  return l
}

export function shortOs(os: string) { return os.replace(/^Microsoft /, '').replace(/\s*\(.*\)$/, '') }
export function shortCpu(c: string) { return c.replace(/\(R\)|\(TM\)|CPU|Processor/g, '').replace(/@.*$/, '').replace(/Core\s*/, '').replace(/\s+/g, ' ').trim() }

function Logs() {
  const open = useApp((s) => s.open)
  const [ref, n] = useRows(22, 3, 20, 0)
  const logs = useLogs(n)
  return <Panel frame="main" card="logs" className="sys-logs" title={t('SYSTEM LOGS')} icon={<span className="head-orb sm"><Icon name="scan" size={18} /></span>} right={<button type="button" className="link" onClick={() => open({ kind: 'logs' })}>{t('View All')}</button>}><div ref={ref} className="logs-in"><LogLines events={logs} limit={n} /></div></Panel>
}
const cols = (ids: string[], fr: Record<string, number>) => ids.map((x) => `minmax(0, ${fr[x]}fr)`).join(' ')

export function System() {
  const { snap, recent, settings, open } = useApp()
  const h = useHardware()
  const get = useCards(), grow = useFit((s) => s.grow), icons = settings.iconScale ?? 1
  const [head, { w: hw }] = useSize<HTMLDivElement>()
  const hist = (f: (s: (typeof recent)[number]) => number | null) => recent.slice(-28).map(f)
  const b = snap?.battery ?? null
  const na = t('Not available')
  const bars: [string, string, string, number | null, string][] = [
    ['cpu', 'CPU', 'cpu', snap?.cpu ?? null, 'cpu'], ['memory', t('Memory'), 'memory', snap?.mem ?? null, 'memory'],
    ['storage', t('Storage'), 'storage', snap?.disk ?? null, 'storage'], ['battery', t('Battery'), 'battery', b?.percent ?? null, 'batteryV'],
  ]
  const r1 = visible(get, ['gauges', 'live']), r2 = visible(get, ['history', 'info', 'hardware']), r3 = visible(get, ['logs', 'quickS']), r4 = visible(get, ['programs', 'drives'])
  const rows4 = [{ ids: r1, min: 326, fr: 363 }, { ids: r2, min: Math.max(212, 72 + 170 * icons / grow), fr: 251 }, { ids: r3, min: 156, fr: 172 }, { ids: r4, min: 190, fr: 235 }]
  const rows: [string, string][] = h ? [
    ['OS', shortOs(h.os)], ['CPU', shortCpu(h.cpu)], ['RAM', `${(h.ramTotal / 1073741824).toFixed(1)} GB${h.ramType ? ` (${h.ramType})` : ''}`],
    ['GPU', h.gpus.map((g) => g.name.replace(/\(R\)|\(TM\)/g, '')).join(' + ') || na], [t('Storage'), `${bytes(h.storageTotal)}${h.storageType ? ` (${h.storageType})` : ''}`],
    [t('Hostname'), h.hostname || na], [t('IP Address'), h.ip ?? t('Not connected')],
  ] : []
  return (
    <div className="sys" style={{ '--rows': rows4.filter((r) => r.ids.length).map((r) => `minmax(${Math.round(r.min * grow)}px, ${r.fr}fr)`).join(' ') } as React.CSSProperties}>
      {rows4.every((r) => !r.ids.length) && <Empty icon="eyeOff" title={t('All cards are hidden')}><Button onClick={() => open({ kind: 'cards', screen: 'system' })}>{t('Choose cards…')}</Button></Empty>}
      {r1.length > 0 && <div className="sys-row r1" style={{ '--cols': cols(r1, { gauges: 826, live: 517 }) } as React.CSSProperties}>
      {r1.includes('gauges') && <section className="sys-main panel f-main" aria-labelledby="sm-h">
        <CardMenu id="gauges" />
        <header ref={head} className="screen-head">
          <Emblem size={56} variant="scan" />
          <div><h1 id="sm-h" title={t('SYSTEM MONITOR')} data-tip={t(CARDS.gauges.tip)}>{t('SYSTEM MONITOR')}</h1><p>{t('REAL-TIME HARDWARE AND SYSTEM TELEMETRY')}</p></div>
          <span className="live-tab"><i className="dot" />{t('LIVE')}</span>
          {hw > 0 && <svg className="head-line" width={hw} height="12" fill="none" aria-hidden="true"><path d={`M4 1l6 7H${hw - 12}l6-6`} stroke={tint('#1f669f')} strokeWidth="1.2" /><path d={`M4 1l6 7h20M${hw - 30} 8h18l6-6`} stroke={tint('#48a8e6')} strokeWidth="1.4" /></svg>}
        </header>
        <div className="big-row">
          <Big tone="cpu" icon="cpu" value={snap?.cpu ?? null} label={t('CPU USAGE')} tip={t('How busy the processor is, its current speed and its number of cores.')} history={hist((s) => s.cpu)} detail={<>{snap?.cpuMhz ? `${(snap.cpuMhz / 1000).toFixed(1)} GHz` : snap ? na : '…'}<i>|</i>{h ? t('{n} Cores', { n: h.cores }) : '…'}</>} />
          <Big tone="memory" icon="memory" value={snap?.mem ?? null} label={t('MEMORY USAGE')} tip={t('Working memory in use. Closing programs or browser tabs frees it.')} history={hist((s) => s.mem)} detail={snap ? `${gb(snap.memUsed)} / ${gb(snap.memTotal)}` : '…'} />
          <Big tone="storage" icon="storage" value={snap?.disk ?? null} label={t('STORAGE USAGE')} tip={t('Used space of all built-in drives together.')} history={hist((s) => s.disk)} detail={snap ? `${gb(snap.diskUsed)} / ${gb(snap.diskTotal)}` : '…'} />
          <Big tone="battery" icon="battery" value={b?.percent ?? null} label={t('BATTERY')} tip={t('Charge of the battery. The time left is an estimate by Windows.')} history={hist((s) => s.battery?.percent ?? null)}
            detail={b ? <span className="ok">{b.charging && <Icon name="bolt" size={14} stroke={2} />}{b.charging ? t('Charging') : b.plugged ? t('Plugged in') : b.secondsLeft ? t('{t} remaining', { t: duration(b.secondsLeft) }) : t('On battery')}</span> : snap ? t('No battery detected') : '…'} />
        </div>
      </section>}

      {r1.includes('live') && <Panel frame="main" card="live" className="sys-stats" title={t('LIVE SYSTEM STATISTICS')} icon={<Icon name="trefoil" size={19} className="mini-ic" />}>
        <div className="stats-in">
          <ul className="stat-list">
            <Stat icon="thermometer" label={t('CPU Temperature')} tip={t('Many computers do not tell applications their temperature. Then it says “Not available”.')} value={snap?.temp != null ? temp(snap.temp, settings.tempUnit) : snap ? na : '…'} muted={snap?.temp == null} />
            <Stat icon="gpu" label={t('GPU Load')} tip={t('How busy the graphics processor is.')} value={snap?.gpu != null ? pct(snap.gpu) : snap ? na : '…'} muted={snap?.gpu == null} />
            <Stat icon="download" label={t('Network (Download)')} tip={t('Data this computer receives per second.')} value={snap ? rate(snap.netDown) : '…'} />
            <Stat icon="upload" label={t('Network (Upload)')} tip={t('Data this computer sends per second.')} value={snap ? rate(snap.netUp) : '…'} />
            <Stat icon="clock" label={t('Uptime')} tip={t('Time since Windows was started. With fast startup, shutting down does not reset it, only a restart does.')} value={snap ? duration(snap.uptime) : '…'} />
          </ul>
          <div className="stats-r">
            <MiniChart />
            {[['cpu', 'CPU', snap?.cpu], ['memory', t('Memory'), snap?.mem], ['storage', t('Disk'), snap?.disk], ['battery', t('Battery'), b?.percent]].map(([k, l, v]) => (
              <div key={k as string} className="meter"><span>{l}</span><b>{!snap ? '…' : v == null ? na : pct(v as number)}</b><Bar value={(v as number) ?? null} tone={k as string} /></div>
            ))}
          </div>
        </div>
      </Panel>}
      </div>}

      {r2.length > 0 && <div className="sys-row r2" style={{ '--cols': cols(r2, { history: 604, info: 374, hardware: 349 }) } as React.CSSProperties}>
      {r2.includes('history') && <ActivityChart />}

      {r2.includes('info') && <Panel frame="main" card="info" className="sys-info" title={t('SYSTEM INFORMATION')} icon={<span className="head-orb"><Icon name="vault" size={20} /></span>}>
        <dl>{rows.map(([k, v]) => <div key={k}><dt>{k}</dt><dd title={v}>{v}</dd></div>)}</dl>
        {!h && <div className="skeleton" aria-label={t('Loading')} />}
      </Panel>}

      {r2.includes('hardware') && <Panel frame="main" card="hardware" className="sys-hw" title={t('HARDWARE OVERVIEW')} icon={<Icon name="cpu" size={20} className="mini-ic" />} right={<button type="button" className="link" onClick={() => open({ kind: 'health' })}>{t('Health check')}</button>}>
        <ul>{bars.map(([tone, label, , v, icon]) => <li key={tone} className={tone}><span className="hw-ic"><Icon name={icon} size={23} stroke={1.9} /></span><div className="meter"><span>{label}</span><b>{!snap ? '…' : v == null ? na : pct(v)}</b><Bar value={v} tone={tone} /></div></li>)}</ul>
      </Panel>}
      </div>}

      {r3.length > 0 && <div className="sys-row r3" style={{ '--cols': cols(r3, { logs: 766, quickS: 576 }) } as React.CSSProperties}>
        {r3.includes('logs') && <Logs />}
        {r3.includes('quickS') && <Panel frame="main" card="quickS" className="sys-quick" title={t('QUICK COMMANDS')} icon={<span className="head-orb sm sq"><Icon name="grid" size={18} /></span>} right={<button type="button" className="link" onClick={() => open({ kind: 'palette' })}>{t('View All')}</button>}>
          <div className="tiles three">
            <Tile icon="monitor" label={t('System Info')} cmd="systemInfo" tip={t('Processor, memory, graphics, storage and Windows version.')} onClick={() => open({ kind: 'info' })} />
            <Tile icon="batteryV" label={t('Battery')} cmd="batteryInfo" tip={t('Charge, state and time left.')} onClick={() => open({ kind: 'battery' })} />
            <Tile icon="wifi" label={t('Network')} cmd="networkInfo" tip={t('Address, speed and connection.')} onClick={() => open({ kind: 'network' })} />
            <Tile icon="process" label={t('Process List')} cmd="processList" tip={t('All running programs with their use of processor and memory.')} onClick={() => open({ kind: 'processes' })} />
            <Tile icon="disk" label={t('Disk Usage')} cmd="diskInfo" tip={t('Every drive with its used space.')} onClick={() => open({ kind: 'disks' })} />
            <Tile icon="thermometer" label={t('Temperature')} cmd="temperatureInfo" tip={t('Temperatures this computer reports.')} onClick={() => open({ kind: 'temperature' })} />
          </div>
        </Panel>}
      </div>}
      {r4.length > 0 && <div className="sys-row r4" style={{ '--cols': cols(r4, { programs: 1, drives: 1 }) } as React.CSSProperties}>{r4.includes('programs') && <ProgramsCard />}{r4.includes('drives') && <DrivesCard />}</div>}
    </div>
  )
}
