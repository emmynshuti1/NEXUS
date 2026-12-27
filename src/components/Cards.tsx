import { useEffect, useState } from 'react'
import { addDays } from '../lib/dates'
import { bytes, dayLabel, pct, size, startOfDay, when } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Finding, Item, Proc, Starred, Volume } from '../lib/types'
import { onChanged, useApp } from '../store/app'
import { tint } from '../lib/theme'
import { useEvents } from './Calendar'
import { Icon } from './Icon'
import { Bar, cx, Empty, Panel, useSize } from './ui'

/* Cards for windows with room to spare. They show themselves after zooming out, and can be switched on for good. */

/** How many rows of a list fit. The height of a row follows the text size, and the icon size for rows with a round icon. */
export function useRows(row: number, min: number, max: number, head = 49, icon = 0) {
  const text = useApp((s) => Math.max(s.settings.textScale, 1, (icon * (s.settings.iconScale ?? 1)) / row))
  const [ref, { h }] = useSize<HTMLDivElement>()
  return [ref, Math.max(min, Math.min(max, Math.floor((h - head) / (row * text)) || min)), h] as const
}

export function RemindersCard() {
  const { tasks, reminders, open } = useApp()
  const now = Date.now(), from = startOfDay(now), events = useEvents(from, addDays(from, 14))
  const all = [
    ...events.filter((e) => e.end > now && !(e.allDay && e.rule === 'FREQ=DAILY')).map((e) => ({ key: `e${e.id}-${e.start}`, at: e.start, text: e.title, icon: 'calendar', tab: 'calendar', allDay: e.allDay })),
    ...reminders.filter((r) => !r.done).map((r) => ({ key: `r${r.id}`, at: r.dueAt, text: r.text, icon: 'bell', tab: 'reminders' })),
    ...tasks.filter((x) => x.dueAt && (x.status === 'pending' || x.status === 'running')).map((x) => ({ key: `t${x.id}`, at: x.dueAt!, text: x.title, icon: 'checkbox', tab: 'tasks' })),
  ].sort((a, b) => a.at - b.at)
  return (
    <Panel card="reminders" className="xcard" title={t('COMING UP')} right={<button type="button" className="link" onClick={() => open({ kind: 'calendar' })}>{t('Calendar')}</button>}>
      {all.length > 0 && <ul className="xlist">{all.slice(0, 12).map((x) => <li key={x.key}><button type="button" onClick={() => open(x.tab === 'calendar' ? { kind: 'calendar', day: x.at } : { kind: 'workspace', tab: x.tab })}><Icon name={x.icon} size={18} /><b>{x.text}</b><small className={cx(x.at < now && x.tab !== 'calendar' && 'late')}>{'allDay' in x && x.allDay ? dayLabel(x.at) : when(x.at)}</small></button></li>)}</ul>}
      {!all.length && <Empty icon="bell" title={t('Nothing is planned')}>{t('Say “remind me at 3 PM to stretch”, or add a task with a time.')}</Empty>}
    </Panel>
  )
}

export function NotesCard() {
  const { open, fail } = useApp()
  const [list, set] = useState<Item[]>([]), [v, setV] = useState('')
  useEffect(() => { const load = () => void call<Item[]>('items_list', { kind: 'notes' }).then((l) => set(l ?? [])).catch(() => {}); load(); return onChanged(['notes'], load) }, [])
  const add = () => { const title = v.trim(); if (title) void call('item_save', { kind: 'notes', item: { id: 0, title: title.slice(0, 200), body: '', updatedAt: 0 } }).then(() => setV('')).catch(fail) }
  return (
    <Panel card="notes" className="xcard" title={t('NOTES')} right={<button type="button" className="link" onClick={() => open({ kind: 'workspace', tab: 'notes' })}>{t('View All')}</button>}>
      <form className="xadd" onSubmit={(e) => { e.preventDefault(); add() }}><input value={v} onChange={(e) => setV(e.target.value)} placeholder={t('Write a note and press Enter')} aria-label={t('New note')} /></form>
      {list.length > 0 && <ul className="xlist">{list.slice(0, 12).map((n) => <li key={n.id}><button type="button" onClick={() => open({ kind: 'workspace', tab: 'notes' })}><Icon name="document" size={18} /><b>{n.title}</b><small>{when(n.updatedAt)}</small></button></li>)}</ul>}
    </Panel>
  )
}

export function HealthCard() {
  const { open, snap } = useApp()
  const [h, set] = useState<{ score: number; findings: Finding[] } | null>(null)
  const slow = Math.floor((snap?.ts ?? 0) / 60_000)
  useEffect(() => { void call<{ score: number; findings: Finding[] }>('health').then(set).catch(() => {}) }, [slow])
  const s = h?.score ?? 0
  return (
    <Panel card="healthCard" className="xcard" title={t('COMPUTER HEALTH')} right={<button type="button" className="link" onClick={() => open({ kind: 'health' })}>{t('Details')}</button>}>
      {h && <div className="xhealth"><div className={cx('score', s < 60 ? 'bad' : s < 85 && 'mid')} role="img" aria-label={t('Score {n} of 100', { n: s })}><svg viewBox="0 0 92 92" aria-hidden="true"><circle cx="46" cy="46" r="40" /><circle cx="46" cy="46" r="40" pathLength={100} strokeDasharray={`${s} 100`} /></svg><b>{s}</b></div>
        <ul>{h.findings.slice(0, 4).map((f) => <li key={f.id}><b>{t(f.title)}</b><small>{f.value}</small></li>)}{!h.findings.length && <li><b>{t('Everything looks good')}</b></li>}</ul></div>}
    </Panel>
  )
}

export function SavedCard() {
  const { select, go } = useApp()
  const [list, set] = useState<Starred[]>([])
  useEffect(() => { const load = () => void call<Starred[]>('starred_list').then((l) => set(l ?? [])).catch(() => {}); load(); return onChanged(['conversations', 'starred'], load) }, [])
  return (
    <Panel frame="main" card="saved" className="xcard" title={t('SAVED MESSAGES')}>
      {list.length > 0 && <ul className="xlist two">{list.slice(0, 10).map((m) => <li key={m.id}><button type="button" onClick={() => { void select(m.conversationId); go('assistant') }}><Icon name="star" size={18} /><span><b>{m.excerpt}</b><small>{m.conversation}</small></span></button></li>)}</ul>}
      {!list.length && <Empty icon="star" title={t('Nothing saved yet')}>{t('Open the menu of a message and choose “Save message”.')}</Empty>}
    </Panel>
  )
}

const KIND: Record<string, [string, string]> = { system: ['SYSTEM', '#8B5CFF'], monitor: ['MONITOR', '#5EF08C'], command: ['COMMAND', '#1E9DFF'], ai: ['AI', '#B08AFF'], info: ['INFO', '#14E8D4'], task: ['TASK', '#35EBA6'], workflow: ['WORKFLOW', '#1E9DFF'], model: ['MODEL', '#B08AFF'], update: ['UPDATE', '#1E9DFF'], warning: ['WARNING', '#FFA04A'], error: ['ERROR', '#FF6B81'] }
export function KindsCard() {
  const events = useApp((s) => s.events)
  const n = new Map<string, number>()
  for (const e of events) { const k = e.level === 'error' ? 'error' : e.category; n.set(k, (n.get(k) ?? 0) + 1) }
  const list = [...n].sort((a, b) => b[1] - a[1]), top = list[0]?.[1] ?? 1
  return (
    <Panel frame="cyan" card="kinds" className="xcard" title={t('KINDS OF EVENTS')}>
      {list.length > 0 && <ul className="xbars">{list.slice(0, 8).map(([k, c]) => <li key={k}><span>{t(KIND[k]?.[0] ?? k.toUpperCase())}</span><i><em style={{ width: `${(c / top) * 100}%`, background: tint(KIND[k]?.[1] ?? '#1E9DFF') }} /></i><b>{c}</b></li>)}</ul>}
      {!list.length && <Empty icon="chart" title={t('No activity yet')} />}
    </Panel>
  )
}

export function ProgramsCard() {
  const { open, visible } = useApp()
  const [list, set] = useState<Proc[] | null>(null)
  useEffect(() => {
    if (!visible) return
    const load = () => void call<Proc[]>('processes').then(set).catch(() => {})
    load()
    const h = setInterval(load, 10_000)
    return () => clearInterval(h)
  }, [visible])
  return (
    <Panel frame="main" card="programs" className="xcard" title={t('TOP PROGRAMS')} icon={<Icon name="process" size={20} className="mini-ic" />} right={<button type="button" className="link" onClick={() => open({ kind: 'processes' })}>{t('View All')}</button>}>
      {list ? <table className="xtable"><thead><tr><th scope="col">{t('Program')}</th><th scope="col">CPU</th><th scope="col">{t('Memory')}</th></tr></thead><tbody>{list.slice(0, 12).map((p) => <tr key={p.name}><th scope="row">{p.name.replace(/\.exe$/i, '')}</th><td>{p.cpu.toFixed(1)}%</td><td>{bytes(p.mem, 0)}</td></tr>)}</tbody></table> : <div className="skeleton tall" aria-label={t('Loading')} />}
    </Panel>
  )
}

export function DrivesCard() {
  const { open } = useApp()
  const [list, set] = useState<Volume[]>([])
  useEffect(() => { void call<Volume[]>('volumes').then((v) => set(v ?? [])).catch(() => {}) }, [])
  return (
    <Panel frame="main" card="drives" className="xcard" title={t('DRIVES')} icon={<Icon name="disk" size={20} className="mini-ic" />} right={<button type="button" className="link" onClick={() => open({ kind: 'disks' })}>{t('Details')}</button>}>
      <ul className="xdrives">{list.slice(0, 5).map((v) => { const p = v.total ? (v.used / v.total) * 100 : 0; return <li key={v.mount} className="meter"><span>{v.mount} {v.name}</span><b>{t('{free} free of {total}', { free: size(v.total - v.used), total: size(v.total) })} · {pct(p)}</b><Bar value={p} tone="storage" /></li> })}</ul>
    </Panel>
  )
}
