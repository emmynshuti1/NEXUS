import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { addDays, dateField, fromField, joinRule, monthDays, nextHour, onDay, place, splitRule, timeField, weekOf, weekStart } from '../lib/dates'
import { dated, dayLabel, startOfDay, time, when } from '../lib/format'
import { locale, t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Cal, CalEvent, CalFound } from '../lib/types'
import { onChanged, useApp } from '../store/app'
import { Icon } from './Icon'
import { Button, cx, Dialog, Empty, IconButton, MenuButton, Select, Switch, useSize, type MenuItem } from './ui'

/** An event, a task or a reminder, all drawn in the same way. */
type Entry = CalEvent & { kind: 'event' | 'task' | 'reminder'; done?: boolean }
type View = 'month' | 'week' | 'list'
const hue = (h: number) => ({ '--h': h }) as React.CSSProperties
const own = (e: Entry, id: number) => `${e.kind}${e.id || id}-${e.start}`
const DAY = 86_400_000

export const repeats = (): [string, string][] => [['', t('Once')], ['FREQ=DAILY', t('Every day')], ['FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR', t('Every working day')], ['FREQ=WEEKLY', t('Every week')], ['FREQ=WEEKLY;INTERVAL=2', t('Every two weeks')], ['FREQ=MONTHLY', t('Every month')], ['FREQ=YEARLY', t('Every year')]]
const alarms = (): [string, string][] => [['', t('No reminder')], ['0', t('At the start')], ['5', t('{n} minutes before', { n: 5 })], ['10', t('{n} minutes before', { n: 10 })], ['15', t('{n} minutes before', { n: 15 })], ['30', t('{n} minutes before', { n: 30 })], ['60', t('1 hour before')], ['1440', t('1 day before')]]
const span = (e: Pick<CalEvent, 'start' | 'end' | 'allDay'>) => {
  if (e.allDay) return e.end - e.start > DAY * 1.5 ? `${dayLabel(e.start)} – ${dayLabel(addDays(e.end, -1))}` : `${dayLabel(e.start)}, ${t('all day')}`
  return startOfDay(e.start) === startOfDay(e.end) || e.end === e.start ? `${dayLabel(e.start)}, ${time(e.start)}${e.end > e.start ? ` – ${time(e.end)}` : ''}` : `${when(e.start)} – ${when(e.end)}`
}

function useCalendars() {
  const [s, set] = useState<{ calendars: Cal[]; countries: string[]; country: string } | null>(null)
  const load = useCallback(() => void call<typeof s>('calendar_list').then((x) => x && set(x)).catch(useApp.getState().fail), [])
  useEffect(() => { load(); return onChanged(['calendar'], load) }, [load])
  return s
}
/** Events of a stretch of time, read again whenever a calendar changes. */
export function useEvents(from: number, to: number) {
  const [list, set] = useState<CalEvent[]>([])
  useEffect(() => {
    let on = true
    const load = () => void call<CalEvent[]>('calendar_events', { from, to }).then((l) => on && set(l ?? [])).catch(useApp.getState().fail)
    load()
    const off = onChanged(['calendar'], load)
    return () => { on = false; off() }
  }, [from, to])
  return list
}

export function CalendarView({ found, day: first, onClose }: { found?: CalFound[]; day?: number; onClose: () => void }) {
  const { tasks, reminders, open } = useApp()
  const cals = useCalendars(), start = weekStart()
  const [view, setView] = useState<View>(() => (localStorage.getItem('nexus-cal') as View) || 'month')
  const [day, setDay] = useState(() => startOfDay(first ?? Date.now())), [plans, setPlans] = useState(true)
  const [q, setQ] = useState(''), [hits, setHits] = useState<CalEvent[] | null>(null)
  const [shown, setShown] = useState<Entry | null>(null), [form, setForm] = useState<Partial<CalEvent> | null>(null), [add, setAdd] = useState(!!found?.length)
  const days = useMemo(() => (view === 'month' ? monthDays(day, start) : view === 'week' ? Array.from({ length: 7 }, (_, i) => addDays(weekOf(day, start), i)) : Array.from({ length: 60 }, (_, i) => addDays(day, i))), [view, day, start])
  const events = useEvents(days[0], addDays(days[days.length - 1], 1))
  const all = useMemo(() => {
    const blank = { calendar: 0, calendarName: '', hue: 0, place: '', note: '', url: '', allDay: false, rule: '', alarm: null, editable: false }
    const v: Entry[] = events.map((e) => ({ ...e, kind: 'event' }))
    if (plans) {
      tasks.forEach((x) => { const at = x.dueAt; if (at) v.push({ ...blank, id: x.id, key: at, title: x.title, note: x.detail, start: at, end: at, hue: 150, kind: 'task', done: x.status === 'completed' }) })
      reminders.forEach((r) => v.push({ ...blank, id: r.id, key: r.dueAt, title: r.text, start: r.dueAt, end: r.dueAt, hue: 60, kind: 'reminder', done: r.done }))
    }
    return v.sort((a, b) => +b.allDay - +a.allDay || a.start - b.start)
  }, [events, tasks, reminders, plans])
  useEffect(() => { if (!q.trim()) return setHits(null); const h = setTimeout(() => void call<CalEvent[]>('calendar_search', { text: q }).then((l) => setHits(l ?? [])).catch(useApp.getState().fail), 200); return () => clearTimeout(h) }, [q])
  const go = (v: View) => { setView(v); localStorage.setItem('nexus-cal', v) }
  const step = (n: number) => { const d = new Date(day); setDay(view === 'month' ? new Date(d.getFullYear(), d.getMonth() + n, 1).getTime() : addDays(day, n * (view === 'week' ? 7 : 30))) }
  const pick = (e: Entry) => (e.kind === 'event' ? setShown(e) : open({ kind: 'workspace', tab: e.kind === 'task' ? 'tasks' : 'reminders' }))
  const fresh = (at?: number) => { const s = at ?? (startOfDay(Date.now()) === day ? nextHour() : day + 9 * 3_600_000); setForm({ start: s, end: s + 3_600_000 }) }
  const title = view === 'month' ? dated(day, { month: 'long', year: 'numeric' }) : `${dated(days[0], { day: 'numeric', month: 'short' })} – ${dated(days[days.length - 1], { day: 'numeric', month: 'short', year: 'numeric' })}`
  return (
    <Dialog title={t('Calendar')} className="cal-dialog" onClose={onClose}>
      <div className="cal-bar">
        <span className="cal-step"><IconButton icon="chevronLeft" size={15} label={t('Back')} onClick={() => step(-1)} /><Button onClick={() => setDay(startOfDay(Date.now()))}>{t('Today')}</Button><IconButton icon="chevronRight" size={15} label={t('Next')} onClick={() => step(1)} /></span>
        <b aria-live="polite">{title}</b>
        <input className="grow" type="search" value={q} placeholder={t('Search events')} aria-label={t('Search events')} onChange={(e) => setQ(e.target.value)} />
        <span className="tabs flat" role="tablist" aria-label={t('View')}>{([['month', t('Month')], ['week', t('Week')], ['list', t('List')]] as [View, string][]).map(([id, l]) => <button key={id} type="button" role="tab" aria-selected={view === id} onClick={() => go(id)}>{l}</button>)}</span>
        <Button tone="primary" icon="plus" onClick={() => fresh()}>{t('New event')}</Button>
      </div>
      <div className="cal-body">
        <aside className="cal-side" aria-label={t('Calendars')}>
          <ul>{cals?.calendars.map((c) => <CalRow key={c.id} c={c} />)}
            <li style={hue(150)}><button type="button" role="checkbox" aria-checked={plans} className="cal-tick" onClick={() => setPlans(!plans)}><i>{plans && <Icon name="check" size={11} stroke={3} />}</i><span>{t('Tasks and reminders')}</span></button></li></ul>
          <Button icon="plus" onClick={() => setAdd(true)}>{t('Add calendar')}</Button>
          {cals && !cals.calendars.length && <p className="hint">{t('Bring in your calendar from Google, Outlook or Apple, or the public holidays of your country.')}</p>}
        </aside>
        <div className="cal-main">
          {hits ? (hits.length ? <ul className="cal-list">{hits.map((e) => <Line key={own({ ...e, kind: 'event' }, 0)} e={{ ...e, kind: 'event' }} full onPick={pick} />)}</ul> : <Empty icon="search" title={t('No event was found')} />)
            : view === 'month' ? <Month days={days} all={all} day={day} setDay={setDay} onPick={pick} onNew={fresh} />
              : view === 'week' ? <Week days={days} all={all} onPick={pick} onNew={fresh} />
                : <Agenda days={days} all={all} onPick={pick} />}
        </div>
      </div>
      {shown && <Details e={shown} onClose={() => setShown(null)} onEdit={(one) => { setForm({ ...shown, ...(one ? {} : { key: undefined }) }); setShown(null) }} />}
      {form && cals && <EventForm e={form} cals={cals.calendars} onClose={() => setForm(null)} />}
      {add && cals && <AddCalendar found={found} cals={cals.calendars} countries={cals.countries} country={cals.country} onClose={() => setAdd(false)} />}
    </Dialog>
  )
}

function CalRow({ c }: { c: Cal }) {
  const { open, fail, toast } = useApp()
  const [busy, set] = useState(false)
  const put = (patch: Record<string, unknown>) => void call('calendar_change', { id: c.id, patch }).catch(fail)
  const items: MenuItem[] = [
    { label: t('Rename'), icon: 'edit', run: () => open({ kind: 'prompt', title: t('Rename'), label: t('Name'), value: c.name, action: t('Save'), run: (name) => put({ name }) }) },
    { label: t('Next colour'), icon: 'palette', run: () => put({ hue: c.hue + 47 }) },
    c.alert === -2 ? { label: t('Turn reminders on'), icon: 'bell', run: () => put({ alert: 10 }) } : { label: t('Turn reminders off'), icon: 'bell', run: () => put({ alert: -2 }) },
    ...(c.kind === 'web' || c.kind === 'holidays' ? [{ label: t('Update now'), icon: 'refresh', run: () => { set(true); void call('calendar_sync', { id: c.id }).then(() => toast(t('The calendar is up to date.'), 'ok')).catch(fail).finally(() => set(false)) } }] : []),
    { label: t('Save as file'), icon: 'download', run: () => void call<boolean>('calendar_export', { id: c.id }).then((ok) => ok && toast(t('Calendar saved.'), 'ok')).catch(fail) },
    { label: t('Remove'), icon: 'trash', danger: true, run: () => open({ kind: 'confirm', title: t('Remove {name}?', { name: c.name }), body: c.kind === 'own' || c.kind === 'file' ? t('Its {n} events are deleted from NEXUS.', { n: c.events }) : t('It disappears from NEXUS. The original stays where it is.'), action: t('Remove'), danger: true, run: () => call('calendar_remove', { id: c.id }).catch(fail) }) },
  ]
  return <li style={hue(c.hue)}><button type="button" role="checkbox" aria-checked={c.visible} className="cal-tick" title={c.error || (c.syncedAt ? t('Updated {when}', { when: when(c.syncedAt) }) : c.name)} onClick={() => put({ visible: !c.visible })}><i>{c.visible && <Icon name="check" size={11} stroke={3} />}</i><span>{c.kind === 'own' && c.name === 'My calendar' ? t('My calendar') : c.name}{c.error && <small className="err">{t('Not reached')}</small>}</span></button>{busy ? <span className="spinner" /> : <MenuButton className="icon-btn" label={t('Options of {name}', { name: c.name })} items={items}><Icon name="more" size={15} /></MenuButton>}</li>
}

const Chip = ({ e, onPick }: { e: Entry; onPick: (e: Entry) => void }) => <button type="button" className={cx('cal-chip', e.allDay && 'full', e.done && 'done')} style={hue(e.hue)} title={`${e.title}, ${span(e)}`} onClick={(x) => { x.stopPropagation(); onPick(e) }}>{!e.allDay && <time>{time(e.start).replace(/^0(?=\d)/, '').replace(/:00(?= )/, '').replace(' AM', 'a').replace(' PM', 'p')}</time>}<span>{e.title || t('No title')}</span></button>
function Line({ e, full, onPick }: { e: Entry; full?: boolean; onPick: (e: Entry) => void }) {
  return <li style={hue(e.hue)}><button type="button" className={cx('cal-line', e.done && 'done')} onClick={() => onPick(e)}><i /><time>{full ? span(e) : e.allDay ? t('all day') : e.end > e.start ? `${time(e.start)} – ${time(e.end)}` : time(e.start)}</time><span><b>{e.title || t('No title')}</b>{(e.place || e.calendarName) && <small>{[e.place, e.calendarName].filter(Boolean).join(' · ')}</small>}</span>{e.kind !== 'event' && <Icon name={e.kind === 'task' ? 'checkbox' : 'bell'} size={15} />}{e.rule && <Icon name="refresh" size={13} />}</button></li>
}

function Month({ days, all, day, setDay, onPick, onNew }: { days: number[]; all: Entry[]; day: number; setDay: (d: number) => void; onPick: (e: Entry) => void; onNew: (at: number) => void }) {
  const month = new Date(day).getMonth(), today = startOfDay(Date.now()), text = useApp((s) => Math.max(1, s.settings.textScale))
  const [box, { h }] = useSize<HTMLDivElement>(), room = Math.max(1, Math.floor(((h - 20 - 15 - 18) / 6 - 30) / (19 * text)))
  const list = onDay(all, day)
  const key = (e: React.KeyboardEvent, d: number) => {
    const n = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[e.key]
    if (n == null) { if (e.key === 'Enter' && e.ctrlKey) onNew(d + 9 * 3_600_000); return }
    e.preventDefault()
    setDay(addDays(d, n))
    setTimeout(() => box.current?.querySelector<HTMLElement>('.on > .cal-num')?.focus(), 0)
  }
  return (
    <>
      <div className="cal-month" ref={box}>
        {days.slice(0, 7).map((d) => <span key={d} className="cal-wd">{dated(d, { weekday: 'short' })}</span>)}
        {days.map((d) => {
          const l = onDay(all, d), most = l.length > room ? Math.max(0, room - 1) : room
          return <div key={d} className={cx('cal-cell', new Date(d).getMonth() !== month && 'dim', d === today && 'today', d === day && 'on')} onClick={() => setDay(d)} onDoubleClick={() => onNew(d + 9 * 3_600_000)}>
            <button type="button" className="cal-num" tabIndex={d === day ? 0 : -1} aria-pressed={d === day} aria-label={`${dated(d, { day: 'numeric', month: 'long' })}${l.length ? `, ${t('{n} items', { n: l.length })}` : ''}`} onKeyDown={(e) => key(e, d)}>{new Date(d).getDate()}</button>
            {l.slice(0, most).map((e) => <Chip key={own(e, d)} e={e} onPick={onPick} />)}{l.length > most && <small>{most ? t('{n} more', { n: l.length - most }) : `${l.length} •`}</small>}
          </div>
        })}
      </div>
      <section className="cal-daybox" aria-label={dayLabel(day)}><header><h3>{dayLabel(day)}</h3><IconButton icon="plus" size={15} label={t('New event')} onClick={() => onNew(day + 9 * 3_600_000)} /></header>{list.length ? <ul className="cal-list">{list.map((e) => <Line key={own(e, 0)} e={e} onPick={onPick} />)}</ul> : <p className="hint">{t('Nothing on this day.')}</p>}</section>
    </>
  )
}

function Week({ days, all, onPick, onNew }: { days: number[]; all: Entry[]; onPick: (e: Entry) => void; onNew: (at: number) => void }) {
  const box = useRef<HTMLDivElement>(null), [now, setNow] = useState(Date.now)
  useEffect(() => { if (box.current) box.current.scrollTop = 7 * 48; const h = setInterval(() => setNow(Date.now()), 60_000); return () => clearInterval(h) }, [])
  const today = startOfDay(now), clock = new Date(now), long = (e: Entry) => e.allDay || e.end - e.start >= DAY
  return (
    <div className="cal-week">
      <div className="cal-whead"><span />{days.map((d) => <div key={d} className={cx(d === today && 'today')}><b>{dated(d, { weekday: 'short', day: 'numeric' })}</b>{onDay(all.filter(long), d).map((e) => <Chip key={own(e, d)} e={{ ...e, allDay: true }} onPick={onPick} />)}</div>)}</div>
      <div className="cal-hours" ref={box} tabIndex={0} role="group" aria-label={t('Hours of the week')}>
        <div className="cal-scale" aria-hidden="true">{Array.from({ length: 24 }, (_, h) => <span key={h}>{h ? time(new Date(2026, 0, 5, h).getTime()).replace(':00', '') : ''}</span>)}</div>
        {days.map((d) => <div key={d} className={cx('cal-col', d === today && 'today')} onDoubleClick={(e) => { if (e.target !== e.currentTarget) return; const m = Math.floor(((e.clientY - e.currentTarget.getBoundingClientRect().top) / e.currentTarget.getBoundingClientRect().height) * 48) * 30; const x = new Date(d); onNew(new Date(x.getFullYear(), x.getMonth(), x.getDate(), 0, m).getTime()) }}>
          {place(onDay(all.filter((e) => !long(e)), d), d).map((p) => <button key={own(p.event, 0)} type="button" className={cx('cal-block', p.event.done && 'done', p.height < 40 && 'low')} style={{ ...hue(p.event.hue), top: `${(p.top / 1440) * 100}%`, height: `${(p.height / 1440) * 100}%`, insetInlineStart: `${(p.column / p.columns) * 100}%`, width: `${100 / p.columns}%` }} title={`${p.event.title}, ${span(p.event)}`} onClick={() => onPick(p.event)}><b>{p.event.title || t('No title')}</b><small>{time(p.event.start)}{p.event.place && `, ${p.event.place}`}</small></button>)}
          {d === today && <i className="cal-now" style={{ top: `${((clock.getHours() * 60 + clock.getMinutes()) / 1440) * 100}%` }} />}
        </div>)}
      </div>
    </div>
  )
}
function Agenda({ days, all, onPick }: { days: number[]; all: Entry[]; onPick: (e: Entry) => void }) {
  const with_ = days.map((d) => [d, onDay(all, d)] as const).filter((x) => x[1].length)
  if (!with_.length) return <Empty icon="calendar" title={t('Nothing is planned')}>{t('The next 60 days are free.')}</Empty>
  return <div className="cal-agenda">{with_.map(([d, l]) => <section key={d}><h3>{dayLabel(d)}<small>{dated(d, { weekday: 'long', day: 'numeric', month: 'long' })}</small></h3><ul className="cal-list">{l.map((e) => <Line key={own(e, d)} e={e} onPick={onPick} />)}</ul></section>)}</div>
}

/** Addresses in the text become links that can be pressed. */
const linked = (s: string) => s.split(/(https?:\/\/[^\s<>"]+)/).map((x, i) => (i % 2 ? <button key={i} type="button" className="link" onClick={() => void call('link_open', { url: x }).catch(useApp.getState().fail)}>{x.length > 60 ? `${x.slice(0, 57)}…` : x}</button> : x))
function Details({ e, onClose, onEdit }: { e: Entry; onClose: () => void; onEdit: (one: boolean) => void }) {
  const { open, fail, toast, set, go } = useApp()
  const drop = (key: number | null) => void call('event_delete', { id: e.id, key }).then(() => { toast(t('Event deleted.'), 'ok'); onClose() }).catch(fail)
  const sure = (key: number | null, body: string) => open({ kind: 'confirm', title: t('Delete “{name}”?', { name: e.title }), body, action: t('Delete'), danger: true, run: () => drop(key) })
  const join = /https:\/\/(?:[\w-]+\.)?(?:zoom\.us|meet\.google\.com|teams\.microsoft\.com|teams\.live\.com|webex\.com|whereby\.com|meet\.jit\.si)\/[^\s<>"]+/.exec(`${e.url} ${e.place} ${e.note}`)?.[0]
  const ask = () => { set({ draft: `${t('Help me to prepare for this event.')}\n\n${e.title}\n${span(e)}${e.place ? `\n${e.place}` : ''}${e.note ? `\n\n${e.note.slice(0, 3000)}` : ''}` }); go('assistant'); setTimeout(() => document.getElementById('composer')?.focus(), 80) }
  return (
    <Dialog title={e.title || t('No title')} onClose={onClose} footer={<>{e.editable ? <><Button tone="danger" icon="trash" onClick={() => (e.rule ? sure(null, t('All repetitions are deleted.')) : sure(null, t('The event is deleted.')))}>{e.rule ? t('Delete all') : t('Delete')}</Button>{e.rule && <Button onClick={() => sure(e.key, t('Only this one is deleted. The other repetitions stay.'))}>{t('Delete only this one')}</Button>}</> : <Button icon="copy" onClick={() => void call('event_copy', { id: e.id }).then(() => { toast(t('Copied into your own calendar.'), 'ok'); onClose() }).catch(fail)}>{t('Copy into my calendar')}</Button>}<span className="grow" /><Button icon="chat" onClick={ask}>{t('Prepare with NEXUS')}</Button>{e.editable && e.rule && <Button onClick={() => onEdit(true)}>{t('Change only this one')}</Button>}{e.editable && <Button tone="primary" icon="edit" onClick={() => onEdit(false)}>{e.rule ? t('Change all') : t('Change')}</Button>}</>}>
      <div className="cal-details" style={hue(e.hue)}>
        <p><Icon name="clock" size={17} /><span>{span(e)}</span></p>
        {e.rule && <p><Icon name="refresh" size={17} /><span>{repeats().find((r) => r[0] === splitRule(e.rule).rhythm)?.[1] ?? t('Repeated')}{splitRule(e.rule).until && `, ${t('until {date}', { date: dayLabel(fromField(splitRule(e.rule).until)) })}`}</span></p>}
        {e.place && <p><Icon name="pin" size={17} /><span>{linked(e.place)}</span>{!/^https?:/.test(e.place) && <Button onClick={() => void call('link_open', { url: `https://www.google.com/maps/search/?api=1&query=${encodeURIComponent(e.place)}` }).catch(fail)}>{t('Map')}</Button>}</p>}
        {e.url && <p><Icon name="external" size={17} /><span>{linked(e.url)}</span></p>}
        {e.alarm != null && <p><Icon name="bell" size={17} /><span>{alarms().find((a) => a[0] === String(e.alarm))?.[1] ?? t('{n} minutes before', { n: e.alarm })}</span></p>}
        <p><i className="cal-dot" /><span>{e.calendarName === 'My calendar' ? t('My calendar') : e.calendarName}</span></p>
        {join && <Button tone="primary" icon="external" onClick={() => void call('link_open', { url: join }).catch(fail)}>{t('Join the meeting')}</Button>}
        {e.note && <div className="cal-note">{linked(e.note)}</div>}
      </div>
    </Dialog>
  )
}

function EventForm({ e, cals, onClose }: { e: Partial<CalEvent>; cals: Cal[]; onClose: () => void }) {
  const { fail, toast } = useApp(), write = cals.filter((c) => c.kind === 'own' || c.kind === 'file'), old = splitRule(e.rule ?? ''), one = e.key != null
  const [v, set] = useState({ title: e.title ?? '', place: e.place ?? '', note: e.note ?? '', url: e.url ?? '', start: e.start!, end: e.end!, allDay: !!e.allDay, rhythm: one ? '' : old.rhythm, until: old.until, alarm: e.id ? (e.alarm == null ? '' : String(e.alarm)) : '15', calendar: e.calendar ?? write[0]?.id ?? 0 })
  const put = (p: Partial<typeof v>) => set({ ...v, ...p }), [busy, setBusy] = useState(false)
  const rhythm = repeats(), known = rhythm.some((r) => r[0] === v.rhythm) ? rhythm : [...rhythm, [v.rhythm, t('As before')] as [string, string]]
  // Moving the start takes the end along, as people expect it.
  const move = (s: string) => { const start = fromField(s); if (Number.isFinite(start)) put({ start, end: start + Math.max(0, v.end - v.start) }) }
  const end = v.allDay ? addDays(v.end, v.end > startOfDay(v.end) ? 0 : -1) : v.end
  const wrong = v.allDay ? startOfDay(end) < startOfDay(v.start) : v.end < v.start
  const save = async () => {
    setBusy(true)
    const start = v.allDay ? startOfDay(v.start) : v.start, stop = v.allDay ? addDays(startOfDay(end), 1) : v.end
    try { await call('event_save', { event: { id: e.id ?? 0, key: e.key ?? null, calendar: v.calendar, title: v.title, place: v.place, note: v.note, url: v.url, start, end: stop, allDay: v.allDay, rule: joinRule(v.rhythm, v.until), alarm: v.alarm === '' ? null : +v.alarm } }); toast(e.id ? t('Event changed.') : t('Event added.'), 'ok'); onClose() } catch (x) { fail(x) }
    setBusy(false)
  }
  return (
    <Dialog title={e.id ? t('Change event') : t('New event')} onClose={onClose} footer={<><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="primary" busy={busy} disabled={!v.title.trim() || wrong} onClick={() => void save()}>{t('Save')}</Button></>}>
      <form className="form" onSubmit={(x) => { x.preventDefault(); if (v.title.trim() && !wrong) void save() }}>
        <label>{t('Title')}<input data-autofocus="" value={v.title} maxLength={500} onChange={(x) => put({ title: x.target.value })} /></label>
        <div className="set-row"><div><b>{t('Whole day')}</b></div><Switch checked={v.allDay} label={t('Whole day')} onChange={(allDay) => put(allDay ? { allDay, start: startOfDay(v.start), end: addDays(startOfDay(v.end), 1) } : { allDay, start: startOfDay(v.start) + 9 * 3_600_000, end: startOfDay(v.start) + 10 * 3_600_000 })} /></div>
        <div className="form two">
          <label>{t('Begins')}<input type={v.allDay ? 'date' : 'datetime-local'} value={v.allDay ? dateField(v.start) : timeField(v.start)} onChange={(x) => move(x.target.value)} /></label>
          <label>{t('Ends')}<input type={v.allDay ? 'date' : 'datetime-local'} value={v.allDay ? dateField(end) : timeField(v.end)} aria-invalid={wrong || undefined} onChange={(x) => { const n = fromField(x.target.value); if (Number.isFinite(n)) put({ end: v.allDay ? addDays(n, 1) : n }) }} /></label>
        </div>
        {wrong && <p className="err" role="alert">{t('The end must come after the start.')}</p>}
        <div className="form two">
          {!one && <label>{t('Repeat')}<Select value={v.rhythm} label={t('Repeat')} options={known} onChange={(x) => put({ rhythm: x })} /></label>}
          {!one && v.rhythm && !/COUNT=/.test(v.rhythm) && <label>{t('Until (may stay empty)')}<input type="date" value={v.until} min={dateField(v.start)} onChange={(x) => put({ until: x.target.value })} /></label>}
          <label>{t('Reminder')}<Select value={v.alarm} label={t('Reminder')} options={alarms().some((a) => a[0] === v.alarm) ? alarms() : [...alarms(), [v.alarm, t('{n} minutes before', { n: v.alarm })]]} onChange={(alarm) => put({ alarm })} /></label>
          {write.length > 1 && <label>{t('Calendar')}<Select value={String(v.calendar)} label={t('Calendar')} options={write.map((c): [string, string] => [String(c.id), c.name === 'My calendar' ? t('My calendar') : c.name])} onChange={(x) => put({ calendar: +x })} /></label>}
        </div>
        <label>{t('Place')}<input value={v.place} onChange={(x) => put({ place: x.target.value })} /></label>
        <label>{t('Link')}<input type="url" value={v.url} placeholder="https://" onChange={(x) => put({ url: x.target.value })} /></label>
        <label>{t('Note')}<textarea rows={3} value={v.note} onChange={(x) => put({ note: x.target.value })} /></label>
        <button type="submit" hidden />
      </form>
    </Dialog>
  )
}

const HOW: () => [string, string][] = () => [
  ['Google', t('On calendar.google.com open Settings, choose the calendar on the left, and copy the “Secret address in iCal format”. For a file choose Settings, Import and export, Export.')],
  ['Outlook', t('On outlook.com open Settings, Calendar, Shared calendars. Under “Publish a calendar” choose the calendar and “Can view all details”, publish it, and copy the ICS link.')],
  ['Apple', t('In the Calendar app press the icon beside the calendar, switch on “Public calendar”, and copy the link.')],
]
function AddCalendar({ found: first, cals, countries, country, onClose }: { found?: CalFound[]; cals: Cal[]; countries: string[]; country: string; onClose: () => void }) {
  const { fail, toast, open, settings } = useApp()
  const [way, setWay] = useState<'file' | 'web' | 'days' | ''>(first?.length ? 'file' : ''), [found, setFound] = useState(first ?? []), [busy, setBusy] = useState('')
  const [url, setUrl] = useState(''), [land, setLand] = useState(countries.includes(country) ? country : 'us'), [err, setErr] = useState('')
  const places = useMemo(() => { const n = new Intl.DisplayNames([locale(), 'en'], { type: 'region' }); return countries.map((c): [string, string] => [c, n.of(c.toUpperCase()) ?? c]).sort((a, b) => a[1].localeCompare(b[1], locale())) }, [countries])
  const run = async (what: string, f: () => Promise<string>) => { setBusy(what); setErr(''); try { toast(await f(), 'ok'); onClose() } catch (e) { setErr((e as Error).message) } setBusy('') }
  const pick = async () => { setErr(''); try { const f = await call<CalFound[]>('calendar_pick'); if (f?.length) { setFound(f); setWay('file') } } catch (e) { setErr((e as Error).message) } }
  const tile = (icon: string, a: string, b: string, go: () => void, on = false) => <button type="button" className={cx('cal-way', on && 'on')} aria-pressed={on} onClick={go}><Icon name={icon} size={26} /><b>{a}</b><small>{b}</small></button>
  return (
    <Dialog wide title={t('Add calendar')} onClose={onClose}>
      <div className="cal-ways">
        {tile('document', t('From a file'), t('An .ics file, or the .zip of Google. You can also drop it on the window.'), () => void pick(), way === 'file')}
        {tile('globe', t('From an address'), t('Stays up to date by itself. Read only.'), () => setWay('web'), way === 'web')}
        {tile('star', t('Public holidays'), t('For {n} countries.', { n: countries.length }), () => setWay('days'), way === 'days')}
        {tile('edit', t('Empty calendar'), t('For events you write yourself.'), () => open({ kind: 'prompt', title: t('Empty calendar'), label: t('Name'), value: '', action: t('Add'), run: async (name) => { await call('calendar_new', { name }).then(onClose).catch(fail) } }))}
      </div>
      {err && <p className="err" role="alert">{err}</p>}
      {way === 'file' && found.map((f) => <Import key={f.token} f={f} cals={cals} onDone={() => { const rest = found.filter((x) => x.token !== f.token); setFound(rest); if (!rest.length) onClose() }} />)}
      {way === 'web' && <form className="form" onSubmit={(e) => { e.preventDefault(); if (url.trim()) void run('web', async () => { await call('calendar_subscribe', { url, name: '' }); return t('The calendar has been added.') }) }}>
        <label>{t('Address of the calendar')}<input data-autofocus="" autoFocus value={url} spellCheck={false} placeholder="https://….ics" onChange={(e) => setUrl(e.target.value)} /></label>
        <div className="bar-row"><Button type="submit" tone="primary" busy={busy === 'web'} disabled={!url.trim() || settings.localOnly}>{t('Add')}</Button><small className="hint">{settings.localOnly ? t('Local-only mode is on.') : t('The address is stored like a password in Windows and read again every hour.')}</small></div>
        {HOW().map(([name, text]) => <details key={name} className="act-group"><summary><b>{t('Where do I find it in {name}?', { name })}</b><Icon name="chevronDown" size={13} stroke={2} /></summary><p>{text}</p></details>)}
      </form>}
      {way === 'days' && <form className="form" onSubmit={(e) => { e.preventDefault(); void run('days', async () => { await call('calendar_holidays', { country: land, name: t('Holidays: {country}', { country: places.find((p) => p[0] === land)?.[1] ?? land }) }); return t('The holidays have been added.') }) }}>
        <label>{t('Country')}<Select value={land} label={t('Country')} options={places} onChange={setLand} /></label>
        <div className="bar-row"><Button type="submit" tone="primary" busy={busy === 'days'} disabled={settings.localOnly}>{t('Add')}</Button><small className="hint">{settings.localOnly ? t('Local-only mode is on.') : t('Read from the public holiday calendars of Google.')}</small></div>
      </form>}
    </Dialog>
  )
}
function Import({ f, cals, onDone }: { f: CalFound; cals: Cal[]; onDone: () => void }) {
  const { fail, toast } = useApp(), write = cals.filter((c) => c.kind === 'own' || c.kind === 'file'), same = write.find((c) => c.name === f.name)
  const [to, setTo] = useState(same ? String(same.id) : ''), [name, setName] = useState(f.name), [busy, set] = useState(false)
  const day = (x: number | null) => (x == null ? '' : dated(x, { day: 'numeric', month: 'short', year: 'numeric' }))
  const run = async () => { set(true); try { const r = await call<{ new: number; renewed: number }>('calendar_import', { token: f.token, name, target: to ? +to : null }); toast(r.renewed ? t('{a} new events, {b} renewed.', { a: r.new, b: r.renewed }) : t('{n} events added.', { n: r.new }), 'ok'); onDone() } catch (e) { fail(e) } set(false) }
  return (
    <section className="cal-found"><header><Icon name="calendar" size={24} /><div><b>{f.name}</b><small>{[t('{n} events', { n: f.count }), f.repeated ? t('{n} repeated', { n: f.repeated }) : '', `${day(f.first)} – ${day(f.last)}`].filter(Boolean).join(' · ')}</small></div></header>
      {f.samples.length > 0 && <p>{f.samples.join(', ')}…</p>}
      <div className="bar-row wrap"><Select value={to} label={t('Into which calendar')} options={[['', t('New calendar')], ...write.map((c): [string, string] => [String(c.id), c.name === 'My calendar' ? t('My calendar') : c.name])]} onChange={setTo} />{!to && <input className="grow" value={name} aria-label={t('Name')} onChange={(e) => setName(e.target.value)} />}<Button tone="primary" busy={busy} disabled={!to && !name.trim()} onClick={() => void run()}>{t('Import')}</Button></div></section>
  )
}
