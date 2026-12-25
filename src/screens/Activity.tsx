import { useVirtualizer } from '@tanstack/react-virtual'
import { Fragment, useCallback, useEffect, useRef, useState } from 'react'
import { Person } from '../components/Avatar'
import { Board } from '../components/Board'
import { Composer } from '../components/Composer'
import { Feed, LogLines, look, QuickActions } from '../components/feeds'
import { Icon } from '../components/Icon'
import { KindsCard, useRows } from '../components/Cards'
import { CARDS, setCard, useCards, } from '../lib/cards'
import { useFit } from '../lib/fit'
import { useArranged } from '../lib/layout'
import { sideRows } from './Assistant'
import { cx, Empty, IconButton, MenuButton, Panel, Select, useSize } from '../components/ui'
import { dayLabel, stamp, startOfDay } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { ActivityEvent } from '../lib/types'
import { onChanged, useApp } from '../store/app'
import { useLogs } from './System'
import { tint } from '../lib/theme'

const SOURCE: Record<string, string> = { nexus: 'NEXUS', monitor: 'SYSTEM MONITOR', user: 'USER', system: 'SYSTEM' }
const CATEGORIES = ['', 'system', 'monitor', 'command', 'ai', 'info', 'task', 'workflow', 'model', 'update', 'warning', 'error'] as const
const BADGE: Record<string, string> = { system: 'purple', monitor: 'green', command: 'blue', ai: 'purple', info: 'teal', task: 'teal', workflow: 'blue', model: 'purple', update: 'blue', warning: 'orange' }

/** The person's own words are the message. For everything else the title is, with the detail below. */
export function body(e: ActivityEvent): [string, string] {
  return e.source === 'user' && e.category === 'command' && e.detail ? [e.detail, ''] : [e.title === 'System check completed' ? t('System check completed successfully.') : t(e.title), t(e.detail)]
}

function Stream({ query }: { query: { category: string; text: string; from: number | null; to: number | null } }) {
  const { open, fail, events: live, settings, avatar } = useApp()
  const [list, set] = useState<ActivityEvent[]>([])
  const [more, setMore] = useState(true)
  const [loading, setLoading] = useState(true)
  const box = useRef<HTMLDivElement>(null)
  const q = JSON.stringify(query)
  const load = useCallback(async (beforeId?: number) => {
    setLoading(true)
    try {
      const r = await call<ActivityEvent[]>('activity_list', { query: { ...JSON.parse(q), beforeId, limit: 100 } })
      set((p) => (beforeId ? [...p, ...r] : r))
      setMore(r.length === 100)
    } catch (e) { fail(e) }
    setLoading(false)
  }, [q, fail])
  useEffect(() => { void load(); return onChanged(['activity'], () => void load()) }, [load])
  const top = live[0]?.id ?? 0
  useEffect(() => { if (top && top > (list[0]?.id ?? 0) && (box.current?.scrollTop ?? 0) < 60) void load() }, [top]) // eslint-disable-line react-hooks/exhaustive-deps
  const v = useVirtualizer({ count: list.length, getScrollElement: () => box.current, estimateSize: () => 95, overscan: 6, getItemKey: (i) => list[i].id })
  const items = v.getVirtualItems()
  const last = items.at(-1)?.index ?? 0
  useEffect(() => { if (more && !loading && list.length && last > list.length - 15) void load(list.at(-1)!.id) }, [last]) // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <div ref={box} className="stream" role="feed" aria-busy={loading} aria-label={t('Event stream')} tabIndex={0}>
      <div style={{ height: v.getTotalSize(), position: 'relative' }}>
        {items.map((r) => {
          const e = list[r.index], [msg, sub] = body(e)
          const { icon, tone } = e.source === 'nexus' && e.title.startsWith('System check completed') && e.level === 'info' ? { icon: 'target', tone: 'purple' } : look(e)
          const newDay = r.index > 0 ? startOfDay(list[r.index - 1].ts) !== startOfDay(e.ts) : startOfDay(e.ts) !== startOfDay(Date.now())
          const badge = e.level === 'error' ? 'error' : e.category
          return (
            <article key={r.key} ref={v.measureElement} data-index={r.index} aria-posinset={r.index + 1} aria-setsize={more ? -1 : list.length} className={cx('ev', tone, e.source, !sub && 'short')} style={{ transform: `translateY(${r.start}px)` }}>
              <span className="ev-node" aria-hidden="true" />
              <time dateTime={new Date(e.ts).toISOString()}>{stamp(e.ts)}{newDay && <small>{dayLabel(e.ts)}</small>}</time>
              <button type="button" className="ev-card" onClick={() => open({ kind: 'event', event: e })}>
                <span className={cx('ring lg', tone)}>{e.source === 'user' && avatar ? <Person size={43} /> : <Icon name={icon} size={28} stroke={1.8} />}</span>
                <span className="ev-tx"><strong>{e.source === 'user' && settings.userName ? settings.userName : t(SOURCE[e.source] ?? e.source.toUpperCase())}</strong><b>{msg}</b>{sub && <small>{sub}</small>}</span>
                <em className={cx('tag', e.level === 'error' ? 'red' : BADGE[badge])}>{t(badge.toUpperCase())}</em>
              </button>
            </article>
          )
        })}
      </div>
      {!list.length && !loading && <Empty icon="pulse" title={query.text || query.category ? t('No events match') : t('No activity yet')}>{t('System checks, messages, tasks and warnings appear here as they happen.')}</Empty>}
    </div>
  )
}

function Logs() {
  const open = useApp((s) => s.open)
  const [ref, n] = useRows(22, 3, 18, 0)
  const logs = useLogs(n)
  return <Panel frame="cyan" card="logsL" className="act-logs" title={t('SYSTEM LOGS')} right={<button type="button" className="link pale" onClick={() => open({ kind: 'logs' })}>{t('View All')}</button>}><div ref={ref} className="well"><LogLines events={logs} limit={n} /></div></Panel>
}

export function Activity() {
  const { open, fail, toast } = useApp()
  const get = useCards(), side = get('activitySide') !== 'off'
  const { rows: placed, flip, sizes, side: wide } = useArranged('activity'), grow = useFit((f) => f.grow), cards = placed.flat()
  const show = (id: string): React.ReactNode => (({ feedL: () => <Feed upper />, logsL: () => <Logs />, actionsL: () => <QuickActions frame="cyan" />, kinds: () => <KindsCard /> }) as Record<string, () => React.ReactNode>)[id]?.()
  const [head, { w }] = useSize<HTMLElement>()
  const [filter, setFilter] = useState(false)
  useEffect(() => { const h = () => setFilter((v) => !v); window.addEventListener('nexus-filter', h); return () => window.removeEventListener('nexus-filter', h) }, [])
  const [category, setCategory] = useState('')
  const [text, setText] = useState('')
  const [range, setRange] = useState<'all' | 'today' | 'yesterday' | 'week'>('all')
  const day = 86_400_000, today = startOfDay(Date.now())
  const span: [number | null, number | null] = { all: [null, null] as [null, null], today: [today, null] as [number, null], yesterday: [today - day, today] as [number, number], week: [today - 6 * day, null] as [number, null] }[range]
  const query = { category, text, from: span[0], to: span[1] }
  const exp = (format: string) => void call<boolean>('activity_export', { format, query }).then((ok) => ok && toast(t('Activity exported.'), 'ok')).catch(fail)
  const m = w / 2
  return (
    <Board screen="activity" className={cx('act', (!side || !cards.length) && 'alone', flip && 'flipped', !!wide && 'sized')} style={wide ? ({ '--side': `${wide * 100}%` } as React.CSSProperties) : undefined} show={show}>
      <section className="act-main panel f-cyan" aria-labelledby="act-h">
        <header ref={head} className="screen-head">
          <span className="pulse-orb"><Icon name="pulse" size={34} stroke={1.7} /></span>
          <div><h1 id="act-h">{t('ACTIVITY')}</h1><p>{t('NEXUS OPERATIONAL EVENT STREAM')}</p></div>
          <div className="act-tools">
            <IconButton icon="sliders" size={18} label={t('Search and filter')} cmd="filterActivity" tip={t('Find events by words, category or date.')} aria-pressed={filter} className={cx(filter && 'on')} onClick={() => setFilter(!filter)} />
            <MenuButton label={t('Export')} className="icon-btn" items={[{ label: t('Export as CSV'), icon: 'document', run: () => exp('csv') }, { label: t('Export as JSON'), icon: 'document', run: () => exp('json') }]}><Icon name="upload" size={18} /></MenuButton>
            <IconButton icon="sidebar" size={18} className={cx('side-tool', !side && 'on')} label={side ? t('Hide the right column') : t('Show the right column')} cmd="sideColumn" tip={t(CARDS.activitySide.tip)} aria-pressed={!side} onClick={() => setCard('activitySide', side ? 'off' : 'on', true)} />
          </div>
          <span className="pill big ok" title={t('LIVE')} data-tip={t('New events appear here the moment they happen.')}><i className="dot" />{t('LIVE')}</span>
          <button type="button" className="pill-btn" title={t('Clear Activity')} data-tip={t('Deletes the list of events, after asking you. Conversations and tasks stay.')} onClick={() => open({ kind: 'confirm', title: t('Clear all activity?'), body: t('Every recorded event will be permanently deleted. Conversations and tasks are not affected.'), action: t('Clear Activity'), danger: true, run: () => call('activity_clear').catch(fail) })}><Icon name="trash" size={21} />{t('Clear Activity')}</button>
          {w > 0 && <svg className="head-line" width={w} height="16" fill="none" aria-hidden="true"><path d={`M2 6l6 7H${m - 58}l3-7h${Math.min(190, m - 80)}l5-5h${Math.max(10, m - Math.min(190, m - 80) - 60)}M${m + 60} 13H${w - 8}l6-6`} stroke={tint('#1f7db8')} strokeWidth="1.2" /><path d={`M2 6l6 7h22M${m - 55} 6h${Math.min(190, m - 80)}M${w - 40} 13h32l6-6`} stroke={tint('#38bdec')} strokeWidth="1.4" /></svg>}
        </header>
        {filter && (
          <div className="act-filter" role="search">
            <span className="search sm"><Icon name="search" size={15} /><input autoFocus value={text} onChange={(e) => setText(e.target.value)} placeholder={t('Search events')} aria-label={t('Search events')} /></span>
            <Select value={category} onChange={setCategory} label={t('Category')} options={CATEGORIES.map((c) => [c, c ? t(c.toUpperCase()) : t('All categories')])} />
            <Select value={range} onChange={setRange} label={t('Date range')} options={[['all', t('Any date')], ['today', t('Today')], ['yesterday', t('Yesterday')], ['week', t('7 days')]]} />
          </div>
        )}
        <Stream query={query} />
        {get('actComposer') !== 'off' && <Composer variant="activity" />}
      </section>
      {side && cards.length > 0 && <div className="act-side" style={{ '--rows': sideRows(cards, get, { feedL: 353, logsL: 208, actionsL: 204, kinds: 220 }, sizes, grow) } as React.CSSProperties}>{cards.map((id) => <Fragment key={id}>{show(id)}</Fragment>)}</div>}
    </Board>
  )
}
