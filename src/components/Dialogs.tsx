import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { COMMANDS, conversationItems, QUICK, QUICK_MAX } from '../lib/commands'
import { body } from '../screens/Activity'
import { shortCpu, shortOs, useHardware, useLogs } from '../screens/System'
import { bytes, dayLabel, duration, pct, rate, size, startOfDay, temp, time, when } from '../lib/format'
import { t, locale } from '../lib/i18n'
import { call, on } from '../lib/ipc'
import type { ActivityEvent, Conversation, Hit, Item, Proc, Starred, Step, Task, TaskStatus, Updates, Volume, Workflow } from '../lib/types'
import { onChanged, useApp, type Modal } from '../store/app'
import { PictureDialog } from './Avatar'
import { BriefingView, CheatSheet, FocusView, HealthView, InsightsView } from './Extras'
import { News } from './Guide'
import { look, LogLines } from './feeds'
import { Icon } from './Icon'
import { Preview } from './Preview'
import { MeetingDialog } from './Meeting'
import { Markdown } from './Markdown'
import { useModels } from './ModelPicker'
import { CardsDialog, StatusDialog } from './Panels'
import { Bar, Button, cx, Dialog, Empty, IconButton, MenuButton, Select } from './ui'

const Rows = ({ rows }: { rows: [string, React.ReactNode][] }) => <dl className="kv">{rows.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>

function Info({ onClose }: { onClose: () => void }) {
  const h = useHardware()
  const { snap, version, toast } = useApp()
  const rows: [string, string][] = h ? [
    [t('Operating system'), `${shortOs(h.os)} (${h.osBuild})`], [t('Processor'), shortCpu(h.cpu)], [t('Cores and threads'), `${h.cores} / ${h.threads}`], [t('Architecture'), h.arch],
    [t('Memory'), `${bytes(h.ramTotal)}${h.ramType ? ` ${h.ramType}` : ''}`],
    ...h.gpus.map((g, i): [string, string] => [h.gpus.length > 1 ? `${t('Graphics')} ${i + 1}` : t('Graphics'), `${g.name}${g.vram > 2 ** 28 ? ` (${bytes(g.vram)})` : ''}`]),
    [t('Storage'), `${bytes(h.storageTotal)}${h.storageType ? ` ${h.storageType}` : ''}, ${t('{n} free', { n: bytes(h.storageFree) })}`], [t('Hostname'), h.hostname], [t('IP Address'), h.ip ?? t('Not connected')],
    [t('Uptime'), snap ? duration(snap.uptime) : '—'], ['NEXUS', version],
  ] : []
  return (
    <Dialog title={t('System Info')} onClose={onClose} footer={<><Button icon="refresh" onClick={() => { void call('system_check'); toast(t('System check completed.'), 'ok') }}>{t('Run system check')}</Button><Button icon="copy" onClick={() => void navigator.clipboard.writeText(rows.map((r) => r.join(': ')).join('\n')).then(() => toast(t('Copied to the clipboard.'), 'ok'))}>{t('Copy')}</Button></>}>
      {h ? <Rows rows={rows} /> : <div className="skeleton tall" />}
    </Dialog>
  )
}

function BatteryView({ onClose }: { onClose: () => void }) {
  const b = useApp((s) => s.snap?.battery)
  return (
    <Dialog title={t('Battery')} onClose={onClose}>
      {b ? <><Bar value={b.percent} tone="battery" /><Rows rows={[[t('Charge'), pct(b.percent)], [t('State'), b.charging ? t('Charging') : b.plugged ? t('Plugged in, not charging') : t('On battery')], [t('Time remaining'), b.secondsLeft ? duration(b.secondsLeft) : b.plugged ? t('Connected to power') : t('Windows is still estimating')]]} /></>
        : <Empty icon="battery" title={t('No battery detected')}>{t('This computer runs on mains power.')}</Empty>}
    </Dialog>
  )
}
function NetworkView({ onClose }: { onClose: () => void }) {
  const { snap, online } = useApp()
  const h = useHardware()
  return <Dialog title={t('Network')} onClose={onClose}><Rows rows={[[t('Status'), online ? t('Connected') : t('Not connected')], [t('IP Address'), h?.ip ?? '—'], [t('Hostname'), h?.hostname ?? '—'], [t('Network (Download)'), snap ? rate(snap.netDown) : '—'], [t('Network (Upload)'), snap ? rate(snap.netUp) : '—']]} /></Dialog>
}
function TemperatureView({ onClose }: { onClose: () => void }) {
  const { snap, settings } = useApp()
  return (
    <Dialog title={t('Temperature')} onClose={onClose}>
      {snap?.temp != null ? <><Rows rows={[[t('System thermal zone'), temp(snap.temp, settings.tempUnit)]]} /><p className="hint">{t('Windows reports the hottest ACPI thermal zone. It follows the processor closely but is not a direct core reading.')}</p></>
        : <Empty icon="thermometer" title={t('No temperature sensor available')}>{t('This computer does not offer temperature readings to normal applications.')}</Empty>}
    </Dialog>
  )
}
function Processes({ onClose }: { onClose: () => void }) {
  const [list, set] = useState<Proc[] | null>(null)
  const [by, setBy] = useState<'mem' | 'cpu' | 'name'>('mem')
  useEffect(() => {
    let gone = false, h = 0
    const load = async () => { const p = await call<Proc[]>('processes').catch(() => null); if (!gone) { if (p) set(p); h = window.setTimeout(load, 3000) } }
    void load()
    return () => { gone = true; clearTimeout(h) }
  }, [])
  const rows = useMemo(() => [...(list ?? [])].sort((a, b) => (by === 'name' ? a.name.localeCompare(b.name) : b[by] - a[by])), [list, by])
  const th = (k: typeof by, l: string) => <th aria-sort={by === k ? (k === 'name' ? 'ascending' : 'descending') : undefined}><button type="button" onClick={() => setBy(k)}>{l}</button></th>
  return (
    <Dialog wide title={t('Process List')} onClose={onClose}>
      {!list ? <div className="skeleton tall" /> : <table className="grid"><thead><tr>{th('name', t('Program'))}{th('cpu', 'CPU')}{th('mem', t('Memory'))}</tr></thead><tbody>{rows.map((p) => <tr key={p.name}><td>{p.name}{p.count > 1 && <small> ×{p.count}</small>}</td><td>{p.cpu.toFixed(1)}%</td><td>{bytes(p.mem, 0)}</td></tr>)}</tbody></table>}
    </Dialog>
  )
}
function Disks({ onClose }: { onClose: () => void }) {
  const [v, set] = useState<Volume[] | null>(null)
  useEffect(() => { void call<Volume[]>('volumes').then(set) }, [])
  return <Dialog title={t('Disk Usage')} onClose={onClose}>{v?.map((d) => <div key={d.mount} className="disk"><div><b>{d.name || t('Local disk')} ({d.mount.replace('\\', '')})</b><span>{t('{a} of {b} used', { a: bytes(d.used), b: bytes(d.total) })}</span></div><Bar value={(d.used / d.total) * 100} tone="storage" /><small>{[d.kind !== 'Unknown' ? d.kind : '', d.fs, d.removable ? t('Removable') : ''].filter(Boolean).join(' · ')}</small></div>) ?? <div className="skeleton tall" />}</Dialog>
}

const toLocal = (ts: number) => { const d = new Date(ts - new Date(ts).getTimezoneOffset() * 60_000); return d.toISOString().slice(0, 16) }

function NewTask({ onClose }: { onClose: () => void }) {
  const { fail, toast } = useApp()
  const [title, setTitle] = useState('')
  const [detail, setDetail] = useState('')
  const [due, setDue] = useState('')
  const [remind, setRemind] = useState(false)
  const [repeat, setRepeat] = useState<'none' | 'daily' | 'weekly'>('none')
  const save = async () => {
    try {
      const at = due ? new Date(due).getTime() : null
      if (remind && at) await call('reminder_add', { text: title, due: at, repeat })
      await call('task_add', { title, detail, due: at })
      toast(t('Task added to the timeline.'), 'ok')
      onClose()
    } catch (e) { fail(e) }
  }
  return (
    <Dialog title={t('Start New Task')} onClose={onClose} footer={<><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="primary" disabled={!title.trim() || (remind && !due)} onClick={() => void save()}>{t('Add task')}</Button></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); if (title.trim()) void save() }}>
        <label>{t('Task')}<input autoFocus data-autofocus="" value={title} maxLength={200} onChange={(e) => setTitle(e.target.value)} /></label>
        <label>{t('Details')}<textarea rows={3} value={detail} onChange={(e) => setDetail(e.target.value)} /></label>
        <label>{t('Due')}<input type="datetime-local" value={due} min={toLocal(Date.now())} onChange={(e) => setDue(e.target.value)} /></label>
        <label className="check"><input type="checkbox" checked={remind} onChange={(e) => setRemind(e.target.checked)} />{t('Remind me at that time')}</label>
        {remind && <label>{t('Repeat')}<Select value={repeat} onChange={setRepeat} label={t('Repeat')} options={[['none', t('Once')], ['daily', t('Every day')], ['weekly', t('Every week')]]} /></label>}
        <button type="submit" hidden />
      </form>
    </Dialog>
  )
}

function Calendar({ onClose }: { onClose: () => void }) {
  const { tasks, reminders, open, fail, settings } = useApp()
  const [month, setMonth] = useState(() => { const d = new Date(); return new Date(d.getFullYear(), d.getMonth(), 1) })
  const [day, setDay] = useState(startOfDay(Date.now()))
  const items = useMemo(() => {
    const m = new Map<number, { at: number; text: string; kind: 'task' | 'reminder'; done: boolean }[]>()
    const add = (at: number, text: string, kind: 'task' | 'reminder', done: boolean) => { const k = startOfDay(at); m.set(k, [...(m.get(k) ?? []), { at, text, kind, done }]) }
    tasks.forEach((x) => add(x.dueAt ?? x.finishedAt ?? x.createdAt, x.title, 'task', x.status === 'completed'))
    reminders.forEach((r) => add(r.dueAt, r.text, 'reminder', r.done))
    return m
  }, [tasks, reminders])
  const start = new Date(month); start.setDate(1 - ((month.getDay() + 6) % 7))
  const days = Array.from({ length: 42 }, (_, i) => new Date(start.getFullYear(), start.getMonth(), start.getDate() + i))
  const shift = (n: number) => setMonth(new Date(month.getFullYear(), month.getMonth() + n, 1))
  const list = (items.get(day) ?? []).sort((a, b) => a.at - b.at)
  return (
    <Dialog wide title={t('Calendar')} onClose={onClose} footer={<><Button icon="external" onClick={() => void call('calendar_open').catch(fail)}>{t('Open Windows calendar')}</Button><Button tone="primary" icon="plus" onClick={() => open({ kind: 'task' })}>{t('New task')}</Button></>}>
      <div className="cal">
        <div>
          <div className="cal-head"><IconButton icon="chevronRight" size={14} className="flip" label={t('Previous month')} onClick={() => shift(-1)} /><b aria-live="polite">{month.toLocaleDateString(locale(), { month: 'long', year: 'numeric' })}</b><IconButton icon="chevronRight" size={14} label={t('Next month')} onClick={() => shift(1)} /></div>
          <div className="cal-grid">
            {days.slice(0, 7).map((d) => <span key={d.getDay()} className="cal-wd">{d.toLocaleDateString(locale(), { weekday: 'short' })}</span>)}
            {days.map((d) => { const k = d.getTime(), n = items.get(k)?.length ?? 0; return <button key={k} type="button" className={cx(d.getMonth() !== month.getMonth() && 'dim', k === startOfDay(Date.now()) && 'today', k === day && 'on')} aria-pressed={k === day} aria-label={`${d.toLocaleDateString(locale(), { day: 'numeric', month: 'long' })}${n ? `, ${t('{n} items', { n })}` : ''}`} onClick={() => setDay(k)}>{d.getDate()}{n > 0 && <i />}</button> })}
          </div>
        </div>
        <div className="cal-day"><h3>{dayLabel(day)}</h3>{list.length ? <ul>{list.map((x, i) => <li key={i} className={cx(x.done && 'done')}><Icon name={x.kind === 'task' ? 'checkbox' : 'bell'} size={15} /><time>{settings.hour12 !== undefined && time(x.at)}</time>{x.text}</li>)}</ul> : <p className="hint">{t('Nothing on this day.')}</p>}</div>
      </div>
    </Dialog>
  )
}

const TABS = [['tasks', 'checkbox', 'Tasks'], ['reminders', 'bell', 'Reminders'], ['notes', 'document', 'Notes'], ['prompts', 'chat', 'Saved prompts'], ['workflows', 'bolt', 'Workflows'], ['documents', 'folder', 'Documents'], ['saved', 'star', 'Saved messages']] as const

function Workspace({ tab, onClose }: { tab: string; onClose: () => void }) {
  const [cur, set] = useState(tab)
  const View = { tasks: Tasks, reminders: Reminders, notes: () => <Items kind="notes" />, prompts: () => <Items kind="prompts" />, workflows: Workflows, documents: Documents, saved: SavedMessages }[cur] ?? Tasks
  return (
    <Dialog wide title={t('Workspace')} onClose={onClose}>
      <div className="tabs" role="tablist">{TABS.map(([id, icon, l]) => <button key={id} type="button" role="tab" aria-selected={cur === id} onClick={() => set(id)}><Icon name={icon} size={15} />{t(l)}</button>)}</div>
      <div role="tabpanel" className="tab-body"><View key={cur} /></div>
    </Dialog>
  )
}
function SavedMessages() {
  const { select, go, fail } = useApp()
  const list = useLoad<Starred[]>('starred_list', {}, ['starred', 'conversations'])
  const show = (x: Starred) => { void select(x.conversationId).then(() => setTimeout(() => document.querySelector(`[data-id="${x.id}"]`)?.scrollIntoView({ block: 'center' }), 120)); go('assistant') }
  if (!list?.length) return <Empty icon="star" title={t('No saved messages')}>{t('Choose “Save message” in the menu of a reply to find it here.')}</Empty>
  return <ul className="rows">{list.map((x) => <li key={x.id}><Icon name="star" size={17} fill /><button type="button" className="grow plain" onClick={() => show(x)}><b>{x.excerpt}</b><small>{x.conversation} · {when(x.createdAt)}</small></button><IconButton icon="close" size={14} label={t('Remove from saved')} onClick={() => void call('message_star', { id: x.id, on: false }).catch(fail)} /></li>)}</ul>
}

/** Places filled in the order of choosing. */
function QuickEditor({ onClose }: { onClose: () => void }) {
  const { settings, save } = useApp()
  const [sel, set] = useState(settings.quickCommands.filter((x) => QUICK[x]))
  const put = (id: string) => set(sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id].slice(0, QUICK_MAX))
  return (
    <Dialog title={t('Choose quick commands')} onClose={onClose} footer={<><Button onClick={() => set(['task', 'calendar', 'info', 'updates', 'clear', 'workflow'])}>{t('Restore defaults')}</Button><Button tone="primary" disabled={!sel.length} onClick={() => { void save({ quickCommands: sel }); onClose() }}>{t('Save')}</Button></>}>
      <p className="hint">{t('{n} of {max} chosen. They appear on the dashboard in this order.', { n: sel.length, max: QUICK_MAX })}</p>
      <ul className="picker-grid">{Object.entries(QUICK).map(([id, q]) => { const n = sel.indexOf(id); return <li key={id}><button type="button" role="checkbox" aria-checked={n >= 0} disabled={n < 0 && sel.length >= QUICK_MAX} title={t(q.label)} data-tip={t(q.tip)} onClick={() => put(id)}><Icon name={q.icon} size={19} /><span>{t(q.label)}</span>{n >= 0 && <i>{n + 1}</i>}</button></li> })}</ul>
    </Dialog>
  )
}

function useLoad<T>(cmd: string, args: object, kinds: string[]) {
  const [v, set] = useState<T | null>(null)
  const a = JSON.stringify(args)
  const load = useCallback(() => void call<T>(cmd, JSON.parse(a)).then(set).catch(useApp.getState().fail), [cmd, a])
  useEffect(() => { load(); return onChanged(kinds, load) }, [load]) // eslint-disable-line react-hooks/exhaustive-deps
  return v
}

function Tasks() {
  const { tasks, open, fail } = useApp()
  const [f, setF] = useState<'open' | 'done' | 'all'>('open')
  const list = tasks.filter((x) => f === 'all' || (f === 'open') === (x.status === 'pending' || x.status === 'running'))
  const put = (x: Task, status: TaskStatus) => void call('task_set', { id: x.id, status }).catch(fail)
  return (
    <>
      <div className="bar-row"><Select value={f} onChange={setF} label={t('Show')} options={[['open', t('Open')], ['done', t('Finished')], ['all', t('All')]]} /><Button tone="primary" icon="plus" onClick={() => open({ kind: 'task' })}>{t('New task')}</Button></div>
      <ul className="rows">{list.map((x) => (
        <li key={x.id}>
          <button type="button" role="checkbox" className="tick" aria-checked={x.status === 'completed'} aria-label={t('Mark {title} as done', { title: x.title })} disabled={x.status === 'running'} onClick={() => put(x, x.status === 'completed' ? 'pending' : 'completed')}><Icon name={x.status === 'completed' ? 'checkbox' : 'square'} size={20} /></button>
          <span className="grow"><b className={cx(x.status === 'completed' && 'struck')}>{x.title}</b><small>{[t({ pending: 'Pending', running: 'Running', completed: 'Completed', failed: 'Failed', cancelled: 'Cancelled' }[x.status]), x.dueAt ? t('due {d}', { d: when(x.dueAt) }) : when(x.finishedAt ?? x.createdAt), x.detail].filter(Boolean).join(' · ')}</small></span>
          <IconButton icon="trash" size={16} label={t('Delete {name}', { name: x.title })} onClick={() => void call('item_delete', { kind: 'tasks', id: x.id }).catch(fail)} />
        </li>))}</ul>
      {!list.length && <Empty icon="checkbox" title={t('No tasks here')} />}
    </>
  )
}
function Reminders() {
  const { reminders, fail } = useApp()
  const [text, setText] = useState(''), [due, setDue] = useState(toLocal(Date.now() + 3_600_000)), [repeat, setRepeat] = useState<'none' | 'daily' | 'weekly'>('none')
  const add = () => void call('reminder_add', { text, due: new Date(due).getTime(), repeat }).then(() => setText('')).catch(fail)
  return (
    <>
      <form className="bar-row" onSubmit={(e) => { e.preventDefault(); add() }}><input className="grow" value={text} onChange={(e) => setText(e.target.value)} placeholder={t('Remind me to...')} aria-label={t('Reminder text')} /><input type="datetime-local" value={due} aria-label={t('Time')} onChange={(e) => setDue(e.target.value)} /><Select value={repeat} onChange={setRepeat} label={t('Repeat')} options={[['none', t('Once')], ['daily', t('Every day')], ['weekly', t('Every week')]]} /><Button type="submit" tone="primary" disabled={!text.trim() || !due}>{t('Add')}</Button></form>
      <ul className="rows">{reminders.map((r) => <li key={r.id}><Icon name="bell" size={18} /><span className="grow"><b className={cx(r.done && 'struck')}>{r.text}</b><small>{when(r.dueAt)}{r.repeat !== 'none' && ` · ${r.repeat === 'daily' ? t('Every day') : t('Every week')}`}</small></span><IconButton icon="trash" size={16} label={t('Delete {name}', { name: r.text })} onClick={() => void call('item_delete', { kind: 'reminders', id: r.id }).catch(fail)} /></li>)}</ul>
      {!reminders.length && <Empty icon="bell" title={t('No reminders')}>{t('NEXUS must be running, or in the system tray, to show them.')}</Empty>}
    </>
  )
}
function Items({ kind }: { kind: 'notes' | 'prompts' }) {
  const { fail, set, go } = useApp()
  const list = useLoad<Item[]>('items_list', { kind }, [kind])
  const [cur, setCur] = useState<Item | null>(null)
  const [q, setQ] = useState('')
  const shown = list?.filter((i) => `${i.title} ${i.body}`.toLowerCase().includes(q.toLowerCase()))
  const save = () => cur && void call<number>('item_save', { kind, item: cur }).then((id) => setCur({ ...cur, id })).catch(fail)
  return (
    <div className="split">
      <div><div className="bar-row"><input className="grow" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('Search')} aria-label={t('Search')} /><IconButton icon="plus" size={18} label={t('New')} onClick={() => setCur({ id: 0, title: '', body: '', updatedAt: 0 })} /></div>
        <ul className="picks">{shown?.map((i) => <li key={i.id}><button type="button" className={cx(cur?.id === i.id && 'on')} onClick={() => setCur(i)}><b>{i.title}</b><small>{when(i.updatedAt)}</small></button></li>)}</ul>{shown?.length === 0 && <p className="hint">{t('Nothing here yet.')}</p>}</div>
      {cur ? <div className="editor"><input value={cur.title} placeholder={t('Title')} aria-label={t('Title')} onChange={(e) => setCur({ ...cur, title: e.target.value })} /><textarea value={cur.body} aria-label={t('Text')} placeholder={kind === 'prompts' ? t('The prompt you want to reuse') : t('Write here')} onChange={(e) => setCur({ ...cur, body: e.target.value })} />
        <div className="bar-row">{cur.id > 0 && <Button tone="danger" icon="trash" onClick={() => void call('item_delete', { kind, id: cur.id }).then(() => setCur(null)).catch(fail)}>{t('Delete')}</Button>}<span className="grow" />{kind === 'prompts' && cur.body && <Button icon="chat" onClick={() => { set({ draft: cur.body }); go('assistant') }}>{t('Use')}</Button>}<Button tone="primary" disabled={!cur.title.trim()} onClick={save}>{t('Save')}</Button></div></div>
        : <Empty icon="document" title={kind === 'notes' ? t('Select or create a note') : t('Select or create a prompt')} />}
    </div>
  )
}

const STEPS: Record<Step['type'], [string, string]> = {
  systemCheck: ['Check the system', ''], openApp: ['Open an application', 'Application name'], openUrl: ['Open a web page', 'https://'], notify: ['Show a notification', 'Message'],
  note: ['Save a note', 'Note text'], task: ['Add a task', 'Task'], wait: ['Wait', 'Seconds'], ask: ['Ask the AI model', 'Prompt'],
}
function Workflows() {
  const { fail, toast } = useApp()
  const list = useLoad<Workflow[]>('workflows_list', {}, ['workflows'])
  const [cur, setCur] = useState<Workflow | null>(null)
  const [run, setRun] = useState<{ id: number; step: number } | null>(null)
  const [out, setOut] = useState('')
  const [apps, setApps] = useState<string[]>([])
  useEffect(() => on<{ id: number; step: number }>('workflow-step', setRun), [])
  useEffect(() => { if (cur && !apps.length) void call<string[]>('apps_list').then(setApps).catch(() => {}) }, [cur, apps.length])
  const start = async (w: Workflow) => {
    setRun({ id: w.id, step: 0 }); setOut('')
    try { setOut(await call<string>('workflow_run', { id: w.id })); toast(t('{name} finished.', { name: w.name }), 'ok') } catch (e) { fail(e) }
    setRun(null)
  }
  const step = (i: number, s: Step | null) => setCur((c) => c && { ...c, steps: s ? c.steps.map((x, j) => (j === i ? s : x)) : c.steps.filter((_, j) => j !== i) })
  const move = (i: number, d: number) => setCur((c) => { if (!c) return c; const s = [...c.steps]; const [x] = s.splice(i, 1); s.splice(i + d, 0, x); return { ...c, steps: s } })
  const make = (type: Step['type']): Step => (type === 'systemCheck' ? { type } : type === 'wait' ? { type, seconds: 5 } : { type, value: '' })
  if (cur) return (
    <div className="form wf">
      <label>{t('Name')}<input autoFocus data-autofocus="" value={cur.name} onChange={(e) => setCur({ ...cur, name: e.target.value })} /></label>
      <label>{t('Description')}<input value={cur.description} onChange={(e) => setCur({ ...cur, description: e.target.value })} /></label>
      <ol className="steps">{cur.steps.map((s, i) => (
        <li key={i}><span>{i + 1}</span><Select value={s.type} onChange={(v) => step(i, make(v))} label={t('Step {n}', { n: i + 1 })} options={(Object.keys(STEPS) as Step['type'][]).map((k) => [k, t(STEPS[k][0])])} />
          {'value' in s && <input className="grow" list={s.type === 'openApp' ? 'apps' : undefined} value={s.value} placeholder={t(STEPS[s.type][1])} aria-label={t(STEPS[s.type][1])} onChange={(e) => step(i, { ...s, value: e.target.value })} />}
          {'seconds' in s && <input type="number" min={1} max={3600} value={s.seconds} aria-label={t('Seconds')} onChange={(e) => step(i, { ...s, seconds: Math.max(1, Math.min(3600, +e.target.value || 1)) })} />}
          <IconButton icon="chevronDown" size={14} className="flip-y" label={t('Move up')} disabled={i === 0} onClick={() => move(i, -1)} /><IconButton icon="chevronDown" size={14} label={t('Move down')} disabled={i === cur.steps.length - 1} onClick={() => move(i, 1)} /><IconButton icon="close" size={14} label={t('Remove step')} onClick={() => step(i, null)} /></li>))}</ol>
      <datalist id="apps">{apps.map((a) => <option key={a} value={a} />)}</datalist>
      <p className="hint">{t('Use {{previous}} in a text to insert the result of the step before it.')}</p>
      <div className="bar-row"><Button icon="plus" onClick={() => setCur({ ...cur, steps: [...cur.steps, make('systemCheck')] })}>{t('Add step')}</Button><span className="grow" /><Button onClick={() => setCur(null)}>{t('Cancel')}</Button><Button tone="primary" onClick={() => void call('workflow_save', { workflow: cur }).then(() => setCur(null)).catch(fail)}>{t('Save')}</Button></div>
    </div>
  )
  return (
    <>
      <div className="bar-row"><span className="grow hint">{t('A workflow runs your own steps in order. Nothing in it was written by a model.')}</span><Button tone="primary" icon="plus" onClick={() => setCur({ id: 0, name: '', description: '', steps: [make('systemCheck')], lastRun: null })}>{t('New workflow')}</Button></div>
      <ul className="rows">{list?.map((w) => { const on = run?.id === w.id; return (
        <li key={w.id}><Icon name="bolt" size={18} /><span className="grow"><b>{w.name}</b><small>{on ? t('Step {a} of {b}', { a: run.step + 1, b: w.steps.length }) : [w.description, t('{n} steps', { n: w.steps.length }), w.lastRun ? t('last run {d}', { d: when(w.lastRun) }) : ''].filter(Boolean).join(' · ')}</small></span>
          {on ? <Button icon="stop" onClick={() => void call('job_cancel', { name: `workflow-${w.id}` })}>{t('Stop')}</Button> : <Button tone="primary" icon="play" disabled={!!run} onClick={() => void start(w)}>{t('Run')}</Button>}
          <IconButton icon="edit" size={16} label={t('Edit {name}', { name: w.name })} onClick={() => setCur(w)} /><IconButton icon="trash" size={16} label={t('Delete {name}', { name: w.name })} onClick={() => void call('item_delete', { kind: 'workflows', id: w.id }).catch(fail)} /></li>) })}</ul>
      {list?.length === 0 && <Empty icon="bolt" title={t('No workflows yet')}><Button onClick={() => void call('workflow_save', { workflow: { id: 0, name: t('Morning check'), description: t('Checks the computer and tells you the result'), steps: [{ type: 'systemCheck' }, { type: 'notify', value: t('NEXUS checked your system.') }], lastRun: null } }).catch(fail)}>{t('Add an example')}</Button></Empty>}
      {out && <div className="wf-out"><Markdown text={out} /></div>}
    </>
  )
}
function Documents() {
  const { fail, go } = useApp()
  const folders = useLoad<{ id: number; path: string; docs: number }[]>('folders_list', {}, ['folders'])
  const [q, setQ] = useState(''), [hits, set] = useState<Hit[] | null>(null)
  useEffect(() => { if (!q.trim()) return set(null); const h = setTimeout(() => void call<Hit[]>('knowledge_search', { text: q }).then(set).catch(fail), 180); return () => clearTimeout(h) }, [q, fail])
  if (folders?.length === 0) return <Empty icon="folder" title={t('No folders authorised')}>{t('Choose which folders NEXUS may read. They are indexed on this computer only.')}<Button tone="primary" onClick={() => go('settings', 'privacy')}>{t('Open Settings')}</Button></Empty>
  return <><div className="bar-row"><input autoFocus data-autofocus="" className="grow" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('Search inside your documents')} aria-label={t('Search inside your documents')} /></div>
    <ul className="rows">{hits?.map((h) => <li key={h.path}><Icon name="document" size={18} /><span className="grow"><b>{h.name}</b><small>{h.snippet}</small><small className="path">{h.path}</small></span><Button onClick={() => void call('document_open', { path: h.path }).catch(fail)}>{t('Open')}</Button></li>)}</ul>
    {hits?.length === 0 && <Empty icon="search" title={t('No documents match')} />}{!hits && <p className="hint">{t('{n} documents indexed.', { n: folders?.reduce((a, f) => a + f.docs, 0) ?? 0 })}</p>}</>
}

export function UpdatesView() {
  const { fail, version, settings, save, installs, updateReady, installed } = useApp()
  const [u, set] = useState<Updates | null>(null), [busy, setBusy] = useState(false), [err, setErr] = useState('')
  const check = useCallback(() => { setBusy(true); setErr(''); void call<Updates>('updates_check').then(set).catch((e) => setErr(e.message)).finally(() => setBusy(false)) }, [])
  useEffect(check, [check])
  const p = installs.update, a = u?.available
  const own = a?.installable && installed
  const state = busy ? t('Checking GitHub releases...') : updateReady ? t('Version {v} is ready to install', { v: updateReady }) : err || (a ? t('Version {v} is available.', { v: a.version }) : t('This is the latest version.'))
  return (
    <>
      <div className={cx('upd', (a || updateReady) && 'new')}>
        <Icon name={a || updateReady ? 'download' : 'check'} size={26} /><span className="grow"><b>NEXUS {version}</b><small className="hint" role="status">{state}</small></span>
        <Button icon="refresh" busy={busy} onClick={check}>{t('Check now')}</Button>
        {updateReady ? <Button tone="primary" icon="refresh" onClick={() => void call('update_install').catch(fail)}>{t('Restart and install')}</Button>
          : own ? <Button tone="primary" icon="download" busy={!!p} onClick={() => void call('update_install').catch(fail)}>{p?.total ? pct((p.done! / p.total) * 100) : t('Download and install')}</Button>
          : a && <Button tone="primary" onClick={() => void call('link_open', { url: a.url })}>{t('Open release page')}</Button>}
      </div>
      {p?.total ? <Bar value={(p.done! / p.total) * 100} tone="cpu" /> : null}
      {!installed && <p className="hint">{t('This copy of NEXUS is not installed, so it cannot replace itself. New versions are on the release page.')}</p>}
      <div className="set-row"><div><b>{t('New versions')}</b><small>{{ auto: t('Downloaded in the background and installed when NEXUS closes. Your data stays.'), download: t('You are told, and one click downloads and installs.'), notify: t('Only a mark at the top. Nothing is downloaded.') }[settings.updateMode]}</small></div><Select value={settings.updateMode} label={t('New versions')} options={[['auto', t('Install automatically')], ['download', t('Ask me first')], ['notify', t('Only tell me')]]} onChange={(updateMode) => void save({ updateMode })} /></div>
      <label className="check"><input type="checkbox" checked={settings.updateCheck} onChange={(e) => void save({ updateCheck: e.target.checked })} />{t('Look for new versions regularly')}</label>
      <label className="check"><input type="checkbox" checked={settings.updatePrereleases} onChange={(e) => void save({ updatePrereleases: e.target.checked })} />{t('Include preview releases')}</label>
      <p className="hint">{t('Every download is compared with the checksum GitHub publishes before it is installed.')}</p>
      {u?.releases.map((r) => <details key={r.version} className="release" open={r.version === (a?.version ?? u.current)}><summary><b>{r.name || r.version}</b>{r.prerelease && <i className="tag orange">{t('PREVIEW')}</i>}<small>{r.date && dayLabel(Date.parse(r.date))}</small></summary><Markdown text={r.notes || t('No notes.')} /></details>)}
    </>
  )
}

const DATA: [string, string, string][] = [['conversations', 'Conversations', 'All conversations and messages'], ['activity', 'Activity', 'The event stream and system logs'], ['tasks', 'Tasks and reminders', 'Including finished tasks'], ['notes', 'Notes and prompts', 'Everything saved in the workspace'],
  ['memories', 'Memories', 'Facts you asked NEXUS to remember'], ['metrics', 'Performance history', 'Charts and availability records'], ['workflows', 'Workflows', 'Your saved workflows'], ['folders', 'Folder permissions', 'Authorised folders and their index. Your files stay.'], ['credentials', 'API keys', 'Keys stored in Windows Credential Manager']]
function ClearData({ onClose }: { onClose: () => void }) {
  const { fail, toast } = useApp()
  const [sel, set] = useState<string[]>([]), [sure, setSure] = useState(false)
  const run = () => void call('data_clear', { kinds: sel }).then(() => { toast(t('Selected data was deleted.'), 'ok'); onClose() }).catch(fail)
  return (
    <Dialog title={t('Clear Data')} onClose={onClose} footer={<><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="danger" disabled={!sel.length} onClick={() => (sure ? run() : setSure(true))}>{sure ? t('Yes, delete permanently') : t('Delete selected')}</Button></>}>
      <p className="hint">{t('Choose what to delete from this computer. This cannot be undone. Make a backup first if you are unsure.')}</p>
      <ul className="rows">{DATA.map(([k, l, d]) => <li key={k}><label className="check grow"><input type="checkbox" checked={sel.includes(k)} onChange={(e) => { setSure(false); set(e.target.checked ? [...sel, k] : sel.filter((x) => x !== k)) }} /><span><b>{t(l)}</b><small>{t(d)}</small></span></label></li>)}</ul>
      {sure && <p className="warn-line" role="alert"><Icon name="alert" size={16} />{t('Press the button again to confirm.')}</p>}
    </Dialog>
  )
}

function Help({ onClose }: { onClose: () => void }) {
  const { settings, go, repo, open, set } = useApp()
  const s = settings.shortcuts
  const card = (icon: string, title: string, text: string, run: () => void) => <button type="button" onClick={run}><Icon name={icon} size={24} /><b>{title}</b><small>{text}</small></button>
  return (
    <Dialog wide title={t('Help')} onClose={onClose} footer={<><Button icon="external" onClick={() => void call('link_open', { url: `${repo}#readme` })}>{t('Documentation')}</Button><Button icon="alert" onClick={() => void call('link_open', { url: `${repo}/issues/new/choose` })}>{t('Report an issue')}</Button></>}>
      <div className="help">
        <div className="help-cards">{card('play', t('Take the tour'), t('Shows where everything is.'), () => { onClose(); go('dashboard'); set({ tour: true }) })}{card('keyboard', t('All shortcuts'), s.cheatSheet, () => { onClose(); open({ kind: 'cheatSheet' }) })}{card('star', t('What is new'), t('The latest version at a glance.'), () => { onClose(); open({ kind: 'news' }) })}{card('mic', t('Voice settings'), t('Listening and speaking, online or offline.'), () => go('settings', 'voice'))}</div>
        <section><h3>{t('Start')}</h3><p>{t('Type in the bar at the bottom of any screen. Shift+Enter makes a new line. Drop files anywhere to attach them.')}</p><p>{t('Type / for commands and your saved prompts. Most of them work without an AI model.')}</p></section>
        <section><h3>{t('Keyboard')}</h3><Rows rows={[[t('Open NEXUS'), s.openApp], [t('Quick assistant'), s.quickAssistant], [t('Search everything'), s.search], [t('New Conversation'), s.newConversation], [t('Talk with NEXUS'), s.conversationMode], [t('Speak'), s.voice]].map(([a, b]): [string, string] => [a, b || t('None')])} /></section>
        <section><h3>{t('Privacy')}</h3><p>{t('Local models answer on this computer and nothing leaves it. Online providers are used only after you add one and choose its model.')}</p></section>
      </div>
    </Dialog>
  )
}

function Logs({ onClose }: { onClose: () => void }) {
  const l = useLogs(400)
  return <Dialog wide title={t('System Logs')} onClose={onClose}><LogLines events={l} limit={400} /></Dialog>
}
function EventView({ e, onClose }: { e: ActivityEvent; onClose: () => void }) {
  const { toast } = useApp()
  const [a, b] = body(e)
  return (
    <Dialog title={a.length > 60 ? t('Event') : a} onClose={onClose} footer={<Button icon="copy" onClick={() => void navigator.clipboard.writeText(`${new Date(e.ts).toISOString()} ${e.source} ${e.category} ${a} ${b}`).then(() => toast(t('Copied to the clipboard.'), 'ok'))}>{t('Copy')}</Button>}>
      <div className="event-view"><span className={cx('ring lg', look(e).tone)}><Icon name={look(e).icon} size={28} /></span><p>{b || a}</p></div>
      <Rows rows={[[t('Time'), when(e.ts)], [t('Source'), e.source.toUpperCase()], [t('Category'), t(e.category.toUpperCase())], [t('Level'), t({ info: 'Information', warning: 'Warning', error: 'Error' }[e.level] ?? e.level)]]} />
    </Dialog>
  )
}

function Conversations({ onClose }: { onClose: () => void }) {
  const { select, go, fail, conversations } = useApp()
  const menu = conversationItems
  const [q, setQ] = useState(''), [list, set] = useState<Conversation[]>(conversations)
  useEffect(() => { const h = setTimeout(() => void call<Conversation[]>('conversations_list', { search: q || null }).then(set).catch(fail), q ? 150 : 0); return () => clearTimeout(h) }, [q, conversations, fail])
  return (
    <Dialog wide title={t('Conversations')} onClose={onClose}>
      <div className="bar-row"><input autoFocus data-autofocus="" className="grow" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('Search titles and messages')} aria-label={t('Search titles and messages')} /></div>
      <ul className="rows">{list.map((c) => <li key={c.id}><Icon name={c.pinned ? 'pin' : 'chat'} size={18} /><button type="button" className="grow plain" onClick={() => { void select(c.id); go('assistant') }}><b>{c.title}</b><small>{[c.folder, when(c.updatedAt), t('{n} messages', { n: c.messages })].filter(Boolean).join(' · ')}</small></button><MenuButton items={menu(c)} label={t('Options for {title}', { title: c.title })} className="icon-btn"><Icon name="more" size={16} stroke={2.6} /></MenuButton></li>)}</ul>
      {!list.length && <Empty icon="search" title={t('No conversations match')} />}
    </Dialog>
  )
}

function Compare({ onClose }: { onClose: () => void }) {
  const list = useModels(true)
  const opts = (list ?? []).flatMap(({ p, models }) => (models ?? []).map((m): [string, string] => [`${p.id}\n${m.id}`, `${m.name} (${p.name})`]))
  const [prompt, setP] = useState(''), [sel, setSel] = useState<[string, string]>(['', ''])
  const [res, setRes] = useState<({ text: string; ms: number; tokens: number | null } | { error: string } | 'busy' | null)[]>([null, null])
  const run = async () => {
    // One after the other: two local models at once would slow each other down and spoil the timing.
    for (const i of [0, 1]) {
      setRes((r) => r.map((x, j) => (j === i ? 'busy' : j > i ? null : x)))
      const [provider, model] = (sel[i] || opts[i]?.[0] || '').split('\n')
      const v = await call<{ text: string; ms: number; tokens: number | null }>('chat_compare', { prompt, provider, model }).catch((e) => ({ error: e.message as string }))
      setRes((r) => r.map((x, j) => (j === i ? v : x)))
    }
  }
  const busy = res.includes('busy')
  return (
    <Dialog wide title={t('Compare models')} onClose={onClose} footer={<Button tone="primary" icon="play" busy={busy} disabled={!prompt.trim() || opts.length < 2} onClick={() => void run()}>{t('Compare')}</Button>}>
      <div className="form"><label>{t('Prompt')}<textarea autoFocus data-autofocus="" rows={3} value={prompt} onChange={(e) => setP(e.target.value)} /></label></div>
      {list && opts.length < 2 && <p className="hint">{t('Install or add at least two models to compare them.')}</p>}
      <div className="compare">{[0, 1].map((i) => { const r = res[i]; return <section key={i}><Select value={sel[i] || opts[i]?.[0] || ''} onChange={(v) => setSel(i ? [sel[0], v] : [v, sel[1]])} label={t('Model {n}', { n: i + 1 })} options={opts} />{r === 'busy' ? <div className="skeleton tall" /> : r && ('error' in r ? <p className="err">{r.error}</p> : <><small className="hint">{(r.ms / 1000).toFixed(1)}s{r.tokens ? ` · ${t('{n} tokens', { n: r.tokens })} · ${((r.tokens * 1000) / r.ms).toFixed(1)}/s` : ''}</small><Markdown text={r.text} /></>)}</section> })}</div>
    </Dialog>
  )
}

function Licenses({ onClose }: { onClose: () => void }) {
  const [text, set] = useState('')
  useEffect(() => { void fetch('/licenses.txt').then((r) => r.text()).then(set) }, [])
  return <Dialog wide title={t('Third-party notices')} onClose={onClose}>{text ? <pre className="licenses" tabIndex={0}>{text}</pre> : <div className="skeleton tall" />}</Dialog>
}

interface Cmd { icon: string; label: string; hint?: string; run: () => void }
/** Global search: commands, conversations, tasks, notes, events and documents in one list. */
function Palette({ onClose, start }: { onClose: () => void; start?: string }) {
  const { go, open, select, tasks } = useApp()
  const keys = useApp((s) => s.settings.shortcuts)
  const [q, setQ] = useState(start ?? ''), [i, setI] = useState(0)
  const [found, set] = useState<Cmd[]>([])
  const box = useRef<HTMLUListElement>(null)
  const cmds = useMemo((): Cmd[] => {
    const m = (icon: string, label: string, x: Modal): Cmd => ({ icon, label: t(label), run: () => { onClose(); open(x) } })
    const g = (icon: string, label: string, s: Parameters<typeof go>[0], tab?: string): Cmd => ({ icon, label: t(label), run: () => go(s, tab) })
    const all = Object.entries(COMMANDS).filter(([id]) => !['openApp', 'search', 'quickNote', 'quickTask', 'briefingAnywhere', 'focusAnywhere', 'systemAnywhere', 'askScreen', 'askClipboard', 'talkAnywhere', 'dictateAnywhere', 'writeTools'].includes(id)).map(([id, c]): Cmd => ({ icon: c.icon, label: t(c.label), hint: keys[id], run: () => { onClose(); setTimeout(c.run, 0) } }))
    return [...all, m('trash', 'Clear Data', { kind: 'clearData' }), m('grid', 'Choose quick commands', { kind: 'quickCommands' }), g('sliders', 'General settings', 'settings', 'general'), g('info', 'About NEXUS', 'settings', 'about')]
  }, [go, open, onClose, keys])
  useEffect(() => {
    setI(0)
    const s = q.trim()
    if (s.length < 2) return set([])
    let gone = false
    const h = setTimeout(async () => {
      const low = s.toLowerCase()
      const [c, n, a, d] = await Promise.all([call<Conversation[]>('conversations_list', { search: s }).catch(() => []), call<Item[]>('items_list', { kind: 'notes' }).catch(() => []), call<ActivityEvent[]>('activity_list', { query: { text: s, limit: 6 } }).catch(() => []), call<Hit[]>('knowledge_search', { text: s }).catch(() => [])])
      if (gone) return
      set([
        ...c.slice(0, 6).map((x): Cmd => ({ icon: 'chat', label: x.title, hint: `${t('Conversation')} · ${when(x.updatedAt)}`, run: () => { void select(x.id); go('assistant') } })),
        ...tasks.filter((x) => x.title.toLowerCase().includes(low)).slice(0, 4).map((x): Cmd => ({ icon: 'checkbox', label: x.title, hint: t('Task'), run: () => { onClose(); open({ kind: 'workspace', tab: 'tasks' }) } })),
        ...n.filter((x) => `${x.title} ${x.body}`.toLowerCase().includes(low)).slice(0, 4).map((x): Cmd => ({ icon: 'document', label: x.title, hint: t('Note'), run: () => { onClose(); open({ kind: 'workspace', tab: 'notes' }) } })),
        ...d.slice(0, 5).map((x): Cmd => ({ icon: 'folder', label: x.name, hint: x.snippet.slice(0, 80), run: () => { onClose(); void call('document_open', { path: x.path }).catch(useApp.getState().fail) } })),
        ...a.map((x): Cmd => ({ icon: look(x).icon, label: body(x)[0], hint: `${t('Activity')} · ${when(x.ts)}`, run: () => { onClose(); open({ kind: 'event', event: x }) } })),
      ])
    }, 140)
    return () => { gone = true; clearTimeout(h) }
  }, [q, go, open, select, onClose, tasks])
  const list = [...cmds.filter((c) => c.label.toLowerCase().includes(q.trim().toLowerCase())), ...found]
  if (q.trim()) list.push({ icon: 'send', label: t('Ask NEXUS: “{q}”', { q: q.trim() }), run: () => { go('assistant'); void useApp.getState().send(q) } })
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); const n = (i + (e.key === 'ArrowDown' ? 1 : -1) + list.length) % list.length; setI(n); box.current?.children[n]?.scrollIntoView({ block: 'nearest' }) }
    if (e.key === 'Enter' && !e.nativeEvent.isComposing) { e.preventDefault(); list[i]?.run() }
  }
  return (
    <Dialog title={t('Search')} onClose={onClose}>
      <div className="search big"><Icon name="search" size={20} /><input autoFocus data-autofocus="" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={key} role="combobox" aria-expanded aria-controls="pal" aria-activedescendant={`pal-${i}`} placeholder={t('Search or run a command')} aria-label={t('Search or run a command')} /></div>
      <ul ref={box} id="pal" className="palette" role="listbox" aria-label={t('Results')}>{list.map((c, n) => <li key={n} id={`pal-${n}`} role="option" aria-selected={n === i} className={cx(n === i && 'on')} onMouseMove={() => setI(n)} onClick={c.run}><Icon name={c.icon} size={18} /><span><b>{c.label}</b>{c.hint && <small>{c.hint}</small>}</span></li>)}</ul>
    </Dialog>
  )
}

function Prompt({ m, onClose }: { m: Extract<Modal, { kind: 'prompt' }>; onClose: () => void }) {
  const [v, set] = useState(m.value)
  const ok = () => { onClose(); void m.run(v) }
  return <Dialog title={m.title} onClose={onClose} footer={<><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="primary" onClick={ok}>{m.action}</Button></>}><form className="form" onSubmit={(e) => { e.preventDefault(); ok() }}><label>{m.label}<input autoFocus data-autofocus="" value={v} onFocus={(e) => e.target.select()} onChange={(e) => set(e.target.value)} /></label></form></Dialog>
}

/** A folder of conversations as a project: its name, and what the assistant should know in it. */
function FolderView({ name, onClose }: { name: string; onClose: () => void }) {
  const { settings, conversations, save, fail, toast, loadConversations } = useApp()
  const [title, setTitle] = useState(name), [note, setNote] = useState(settings.folderNotes?.[name] ?? ''), [busy, setBusy] = useState(false)
  const list = conversations.filter((c) => c.folder === name)
  const move = async (to: string, text: string) => {
    setBusy(true)
    try {
      if (to !== name) for (const c of list) await call('conversation_update', { id: c.id, patch: { folder: to } })
      const notes = { ...settings.folderNotes }
      delete notes[name]
      // Two folders with one name become one. What was known in the other one stays.
      if (to && text.trim()) notes[to] = to !== name && notes[to] && notes[to] !== text ? `${notes[to]}\n${text}` : text
      await save({ folderNotes: notes })
      await loadConversations()
      onClose()
    } catch (e) { fail(e); setBusy(false) }
  }
  const ok = () => void move(title.trim() || name, note).then(() => toast(t('Saved'), 'ok'))
  return <Dialog title={t('Folder “{name}”', { name })} onClose={onClose} footer={<><Button tone="danger" disabled={busy} onClick={() => useApp.getState().open({ kind: 'confirm', title: t('Remove the folder?'), body: t('Its conversations stay. What you have written for NEXUS about this folder is deleted.'), action: t('Remove'), danger: true, run: () => move('', '') })}>{t('Remove the folder')}</Button><span className="grow" /><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="primary" busy={busy} onClick={ok}>{t('Save')}</Button></>}>
    <form className="form" onSubmit={(e) => { e.preventDefault(); ok() }}><label>{t('Name')}<input data-autofocus="" autoFocus value={title} maxLength={60} onChange={(e) => setTitle(e.target.value)} /></label>
      <label>{t('What NEXUS should know here')}<textarea rows={7} value={note} onChange={(e) => setNote(e.target.value)} placeholder={t('For example: This is about my thesis on soil erosion. Answer in French, name your sources, and keep to the APA style.')} /></label></form>
    <p className="hint">{t('This goes along with every question in this folder, so you need not explain it again. Removing the folder keeps its {n} conversations.', { n: list.length })}</p></Dialog>
}

function One({ m, onClose }: { m: Modal; onClose: () => void }) {
  switch (m.kind) {
    case 'info': return <Info onClose={onClose} />
    case 'battery': return <BatteryView onClose={onClose} />
    case 'network': return <NetworkView onClose={onClose} />
    case 'temperature': return <TemperatureView onClose={onClose} />
    case 'processes': return <Processes onClose={onClose} />
    case 'disks': return <Disks onClose={onClose} />
    case 'task': return <NewTask onClose={onClose} />
    case 'folder': return <FolderView name={m.name} onClose={onClose} />
    case 'calendar': return <Calendar onClose={onClose} />
    case 'workspace': return <Workspace tab={m.tab} onClose={onClose} />
    case 'updates': return <Dialog title={t('Updates')} onClose={onClose}><UpdatesView /></Dialog>
    case 'clearData': return <ClearData onClose={onClose} />
    case 'help': return <Help onClose={onClose} />
    case 'palette': return <Palette onClose={onClose} start={m.q} />
    case 'briefing': return <BriefingView onClose={onClose} />
    case 'focus': return <FocusView onClose={onClose} />
    case 'insights': return <InsightsView onClose={onClose} />
    case 'cheatSheet': return <CheatSheet onClose={onClose} />
    case 'health': return <HealthView onClose={onClose} />
    case 'news': return <News onClose={onClose} />
    case 'meeting': return <MeetingDialog onClose={onClose} />
    case 'preview': return <Preview list={m.list} index={m.index} page={m.page} onClose={onClose} />
    case 'picture': return <PictureDialog src={m.src} onClose={onClose} />
    case 'cards': return <CardsDialog screen={m.screen} onClose={onClose} />
    case 'status': return <StatusDialog onClose={onClose} />
    case 'quickCommands': return <QuickEditor onClose={onClose} />
    case 'logs': return <Logs onClose={onClose} />
    case 'event': return <EventView e={m.event} onClose={onClose} />
    case 'conversations': return <Conversations onClose={onClose} />
    case 'compare': return <Compare onClose={onClose} />
    case 'licenses': return <Licenses onClose={onClose} />
    case 'prompt': return <Prompt m={m} onClose={onClose} />
    case 'confirm': return <Dialog title={m.title} onClose={onClose} footer={<><Button autoFocus data-autofocus="" onClick={onClose}>{t('Cancel')}</Button><Button tone={m.danger ? 'danger' : 'primary'} onClick={() => { onClose(); void m.run() }}>{m.action}</Button></>}><p className="confirm-body">{m.body}</p></Dialog>
  }
}

/** A model wants to act. The safe choice has the focus, and closing the dialog means no. */
function ApprovalDialog() {
  const a = useApp((s) => s.approvals[0])
  if (!a) return null
  const answer = (allow: boolean, remember = false) => void call('approval_answer', { id: a.id, allow, remember })
  return (
    <Dialog key={a.id} title={t('Allow this action?')} onClose={() => answer(false)} footer={<><Button autoFocus data-autofocus="" onClick={() => answer(false)}>{t('Do not allow')}</Button>{a.remember && <Button onClick={() => answer(true, true)}>{a.remember === 'group' ? t('Allow all steps in this conversation') : t('Allow in this conversation')}</Button>}<Button tone={a.risk === 'danger' ? 'danger' : 'primary'} onClick={() => answer(true)}>{t('Allow once')}</Button></>}>
      <div className="approval"><Icon name={a.risk === 'danger' ? 'alert' : 'shield'} size={30} /><div><b>{t(a.title)}</b><p>{t('The AI model asked NEXUS to do this. Allow it only if it matches what you want.')}</p></div></div>
      {a.preview && <pre className="preview">{a.preview}</pre>}
      {a.remember === 'group' && <p className="hint">{t('All steps means: NEXUS may read and operate other programs for this conversation without asking each time. It still asks before it sends, buys or deletes something. Move the mouse to take over, press Esc twice to stop.')}</p>}
      {a.reason && <p className="warn-line"><Icon name="alert" size={16} />{a.reason}</p>}
    </Dialog>
  )
}

/** `quiet` is for the small window for speaking, which asks for permission in its own way. */
export function Dialogs({ quiet }: { quiet?: boolean }) {
  const { modals, close, toasts, installs, settings } = useApp()
  // An automatic update works quietly. Everything the user started is shown.
  const p = Object.values(installs).find((x) => x.model !== 'voice' && !(x.model === 'update' && settings.updateMode === 'auto'))
  return (
    <>
      {modals.map((m, i) => <One key={i} m={m} onClose={close} />)}
      {!quiet && <ApprovalDialog />}
      <div className="toasts" aria-live="polite">
        {p && <div className="toast"><span className="spinner" /><span>{p.model === 'runtime' ? 'Ollama' : p.model === 'update' ? 'NEXUS' : p.model}: {p.total ? `${pct((p.done! / p.total) * 100)} · ${size(p.done!)} / ${size(p.total)}` : t(p.phase)}</span></div>}
        {toasts.map((x) => <div key={x.id} className={cx('toast', x.tone)} role={x.tone === 'error' ? 'alert' : undefined}><Icon name={x.tone === 'error' ? 'alert' : x.tone === 'ok' ? 'check' : 'info'} size={17} /><span>{x.text}</span>{x.action && <button type="button" className="link" onClick={() => { x.action!.run(); useApp.setState({ toasts: toasts.filter((o) => o !== x) }) }}>{x.action.label}</button>}</div>)}
      </div>
    </>
  )
}
