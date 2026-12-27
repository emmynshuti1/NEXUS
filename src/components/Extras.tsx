import { useEffect, useMemo, useState } from 'react'
import { COMMANDS, GROUPS } from '../lib/commands'
import { dated, dayLabel, duration, pct, time } from '../lib/format'
import { locale, t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Briefing, Finding, Insights, Weather } from '../lib/types'
import { cue } from '../lib/sound'
import { speak, stopSpeaking, useVoiceState } from '../lib/voice'
import { useApp } from '../store/app'
import { Icon } from './Icon'
import { Button, cx, Dialog, Empty } from './ui'

export const greeting = (d = new Date()) => { const h = d.getHours(); return h < 5 ? t('Good night') : h < 12 ? t('Good morning') : h < 18 ? t('Good afternoon') : t('Good evening') }
const skyIcon = (code: number) => (code <= 2 ? 'sun' : code === 3 || code === 45 || code === 48 ? 'cloud' : 'rain')
const deg = (c: number) => (useApp.getState().settings.tempUnit === 'F' ? `${Math.round(c * 1.8 + 32)}°` : `${Math.round(c)}°`)

export function runFinding(action: string, close: () => void) {
  const { open, toast, fail } = useApp.getState()
  const page = (p: string) => () => void call('windows_settings', { page: p }).catch(fail)
  const all: Record<string, { label: string; run: () => void }> = {
    storage: { label: t('Free up space'), run: page('storage') }, power: { label: t('Power settings'), run: page('power') },
    processes: { label: t('Show programs'), run: () => { close(); open({ kind: 'processes' }) } },
    bin: { label: t('Empty'), run: () => open({ kind: 'confirm', title: t('Empty the Recycle Bin?'), body: t('Everything in it is deleted permanently.'), action: t('Empty'), danger: true, run: () => call('recycle_bin_empty').then(() => toast(t('The Recycle Bin is empty.'), 'ok')).catch(fail) }) },
  }
  return all[action]
}
function Findings({ list, close }: { list: Finding[]; close: () => void }) {
  if (!list.length) return <p className="ok-tx"><Icon name="check" size={16} stroke={2.4} />{t('Nothing needs attention.')}</p>
  return <ul className="rows">{list.map((f) => { const a = runFinding(f.action, close); return <li key={f.id}><Icon name={f.level === 'serious' ? 'alert' : 'info'} size={18} /><span className="grow"><b>{t(f.title)}</b><small>{f.value.replace(/ d$/, ` ${t('days')}`)}</small></span>{a && <Button onClick={a.run}>{a.label}</Button>}</li> })}</ul>
}
function Score({ value }: { value: number }) {
  return <div className={cx('score', value >= 80 ? 'good' : value >= 55 ? 'mid' : 'bad')} role="img" aria-label={t('Health score {n} of 100', { n: value })}><svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="43" pathLength="100" /><circle cx="50" cy="50" r="43" pathLength="100" strokeDasharray={`${value} 100`} /></svg><b>{value}</b></div>
}
export function HealthView({ onClose }: { onClose: () => void }) {
  const [h, set] = useState<{ score: number; findings: Finding[] } | null>(null)
  const load = () => void call<{ score: number; findings: Finding[] }>('health').then(set).catch(useApp.getState().fail)
  useEffect(load, [])
  return (
    <Dialog title={t('Computer health')} onClose={onClose} footer={<Button icon="refresh" onClick={() => { void call('system_check'); load() }}>{t('Check again')}</Button>}>
      {h ? <><div className="health"><Score value={h.score} /><p>{h.score >= 80 ? t('This computer is in good shape.') : h.score >= 55 ? t('A few things would help this computer.') : t('This computer needs some attention.')}</p></div><Findings list={h.findings} close={onClose} /></> : <div className="skeleton tall" />}
    </Dialog>
  )
}

function Sky({ w }: { w: Weather }) {
  return <section className="sky"><header><Icon name={skyIcon(w.code)} size={40} stroke={1.3} /><b>{deg(w.temp)}</b><span>{t(w.text)}<small>{w.place}, {t('feels like {n}', { n: deg(w.feels) })}</small></span></header>
    <ul>{w.days.slice(1).map((d) => <li key={d.date}><small>{dated(new Date(`${d.date}T12:00`), { weekday: 'short' })}</small><Icon name={skyIcon(d.code)} size={20} /><span>{deg(d.max)} <small>{deg(d.min)}</small></span></li>)}</ul><small className="hint">{t('Weather data by Open-Meteo.com')}</small></section>
}
export function briefingText(b: Briefing, name: string): string {
  const s = [`${greeting()}${name ? `, ${name}` : ''}.`]
  if (b.weather) s.push(t('In {place} it is {n} degrees, {sky}.', { place: b.weather.place, n: Math.round(b.weather.temp), sky: t(b.weather.text).toLowerCase() }))
  s.push(b.today.length ? `${t('Due today')}: ${b.today.map((x) => x.title).join(', ')}.` : t('No tasks are due today.'))
  if (b.overdue.length) s.push(`${t('Overdue')}: ${b.overdue.map((x) => x.title).join(', ')}.`)
  if (b.events?.length) s.push(`${t('In your calendar')}: ${b.events.map((e) => `${e.allDay ? '' : `${time(e.start)} `}${e.title}`).join(', ')}.`)
  if (b.reminders.length) s.push(`${t('Reminders')}: ${b.reminders.map((x) => `${time(x.dueAt)} ${x.text}`).join(', ')}.`)
  if (b.findings.length) s.push(`${b.findings.map((f) => t(f.title)).join('. ')}.`)
  return s.join(' ')
}
export function BriefingView({ onClose }: { onClose: () => void }) {
  const { settings, open, go, fail } = useApp()
  const speaking = useVoiceState((s) => s.speaking)
  const [b, set] = useState<Briefing | null>(null)
  useEffect(() => { void call<Briefing>('briefing').then(set).catch((e) => { fail(e); onClose() }); return stopSpeaking }, []) // eslint-disable-line react-hooks/exhaustive-deps
  const list = (l: Briefing['today']) => <ul className="rows">{l.map((x) => <li key={x.id}><Icon name="checkbox" size={17} /><span className="grow">{x.title}</span><small>{x.dueAt ? `${dayLabel(x.dueAt)}, ${time(x.dueAt)}` : ''}</small></li>)}</ul>
  return (
    <Dialog wide title={`${greeting()}${settings.userName ? `, ${settings.userName}` : ''}`} onClose={onClose} footer={<><Button icon={speaking ? 'stop' : 'speaker'} disabled={!b} onClick={() => (speaking ? stopSpeaking() : b && void speak(briefingText(b, settings.userName)))}>{speaking ? t('Stop') : t('Read aloud')}</Button><Button tone="primary" icon="plus" onClick={() => open({ kind: 'task' })}>{t('New task')}</Button></>}>
      {!b ? <div className="skeleton tall" /> : <div className="brief">
        <div>
          {b.overdue.length > 0 && <><h3 className="late">{t('Overdue')}</h3>{list(b.overdue)}</>}
          <h3>{t('Due today')}</h3>{b.today.length ? list(b.today) : <p className="hint">{t('No tasks are due today.')}</p>}
          {b.events?.length > 0 && <><h3>{t('In your calendar')}</h3><ul className="rows">{b.events.map((e) => <li key={`${e.id}-${e.start}`}><Icon name="calendar" size={17} /><span className="grow">{e.title}{e.place && <small>{e.place}</small>}</span><small>{e.allDay ? t('all day') : time(e.start)}</small></li>)}</ul></>}
          {b.reminders.length > 0 && <><h3>{t('Reminders')}</h3><ul className="rows">{b.reminders.map((r) => <li key={r.id}><Icon name="bell" size={17} /><span className="grow">{r.text}</span><small>{time(r.dueAt)}</small></li>)}</ul></>}
          <p className="hint">{t('{a} open tasks, {b} completed yesterday.', { a: b.open, b: b.doneYesterday })}</p>
        </div>
        <div>{b.weather ? <Sky w={b.weather} /> : <section className="sky none"><p className="hint">{settings.localOnly ? t('Weather is off in local-only mode.') : t('Add your town in the settings to see the weather here.')}</p>{!settings.localOnly && <Button onClick={() => go('settings', 'general')}>{t('Open Settings')}</Button>}</section>}
          <h3>{t('Computer health')}</h3><div className="health"><Score value={b.score} /><div><Findings list={b.findings} close={onClose} /></div></div></div>
      </div>}
    </Dialog>
  )
}

/** Seconds left of the running focus session, or null. */
export function useFocusLeft(): number | null {
  const f = useApp((s) => s.focus)
  const [now, set] = useState(Date.now())
  useEffect(() => { if (!f) return; set(Date.now()); const h = setInterval(() => set(Date.now()), 1000); return () => clearInterval(h) }, [f])
  return f ? Math.max(0, Math.ceil((f.until - now) / 1000)) : null
}
const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
/** In the header while a session runs. It also ends the session when its time is up. */
export function FocusPill() {
  const f = useApp((s) => s.focus), left = useFocusLeft()
  useEffect(() => { if (f && left === 0 && Date.now() >= f.until) { void call('focus_end', { minutes: f.minutes, label: f.label, finished: true }).catch(() => {}); useApp.getState().toast(t('Focus session finished. Time for a break.'), 'ok'); cue('done') } }, [f, left])
  if (!f || left == null) return null
  return <button type="button" className="pill focus-pill" title={f.label || t('Focus session')} aria-label={t('Focus session, {n} left', { n: mmss(left) })} onClick={() => useApp.getState().open({ kind: 'focus' })}><Icon name="target" size={16} />{mmss(left)}</button>
}
export function FocusView({ onClose }: { onClose: () => void }) {
  const { focus: f, fail } = useApp()
  const left = useFocusLeft()
  const [min, setMin] = useState(25), [label, setLabel] = useState('')
  const start = () => void call('focus_start', { minutes: min, label }).then(onClose).catch(fail)
  if (f && left != null) return (
    <Dialog title={t('Focus session')} onClose={onClose} footer={<Button tone="danger" icon="stop" onClick={() => void call('focus_end', { minutes: f.minutes, label: f.label, finished: false }).then(onClose).catch(fail)}>{t('End session')}</Button>}>
      <div className="focus-run"><svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="45" pathLength="100" /><circle cx="50" cy="50" r="45" pathLength="100" strokeDasharray={`${(left / (f.minutes * 60)) * 100} 100`} /></svg><b role="timer">{mmss(left)}</b><span>{f.label || t('Stay with one thing.')}</span></div>
    </Dialog>
  )
  return (
    <Dialog title={t('Focus session')} onClose={onClose} footer={<><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="primary" icon="play" onClick={start}>{t('Start')}</Button></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); start() }}>
        <div className="chips" role="radiogroup" aria-label={t('Length')}>{[15, 25, 45, 60, 90].map((n) => <button key={n} type="button" role="radio" aria-checked={min === n} onClick={() => setMin(n)}>{t('{n} min', { n })}</button>)}</div>
        <label>{t('Minutes')}<input type="number" min={1} max={240} value={min} onChange={(e) => setMin(Math.max(1, Math.min(240, +e.target.value || 1)))} /></label>
        <label>{t('What will you work on?')}<input autoFocus data-autofocus="" value={label} maxLength={80} onChange={(e) => setLabel(e.target.value)} /></label>
        <p className="hint">{t('Notifications wait until the end. Reminders still come through.')}</p><button type="submit" hidden />
      </form>
    </Dialog>
  )
}

export function InsightsView({ onClose }: { onClose: () => void }) {
  const [d, set] = useState<Insights | null>(null)
  useEffect(() => { void call<Insights>('insights').then(set).catch(useApp.getState().fail) }, [])
  const top = Math.max(1, ...(d?.days ?? [])), peak = Math.max(1, ...(d?.hours ?? []))
  const total = d?.days.reduce((a, b) => a + b, 0) ?? 0
  const best = d ? d.hours.indexOf(peak) : 0
  const at = (i: number) => dated(Date.now() - (83 - i) * 86_400_000, { day: 'numeric', month: 'long' })
  const bars = (l: [string, number][]) => <ul className="ins-bars">{l.map(([n, v]) => <li key={n}><span>{t(n)}</span><i style={{ width: pct((v / l[0][1]) * 100) }} /><b>{v}</b></li>)}</ul>
  return (
    <Dialog wide title={t('Your insights')} onClose={onClose}>
      {!d ? <div className="skeleton tall" /> : !total ? <Empty icon="chart" title={t('Nothing to show yet')}>{t('Your use of NEXUS appears here after the first messages.')}</Empty> : <div className="ins">
        <ul className="ins-top">{([['chat', total, t('messages in 12 weeks')], ['flame', d.streak, t('days in a row')], ['edit', d.words.toLocaleString(locale()), t('words written')], ['checkbox', d.tasksDone, t('tasks completed')], ['target', duration(d.focusMinutes * 60), t('in focus')], ['star', d.starred, t('saved messages')]] as const).map(([i, v, l]) => <li key={l}><Icon name={i} size={20} /><b>{v}</b><small>{l}</small></li>)}</ul>
        <h3>{t('The last 12 weeks')}</h3><div className="heat" role="img" aria-label={t('{n} messages in the last 12 weeks', { n: total })}>{d.days.map((n, i) => <i key={i} title={`${at(i)}: ${n}`} style={{ opacity: n ? 0.3 + (n / top) * 0.7 : undefined }} className={cx(n > 0 && 'on')} />)}</div>
        <h3>{t('Time of day')}</h3><div className="hours" role="img" aria-label={t('Most active around {h}:00', { h: best })}>{d.hours.map((n, h) => <span key={h} title={`${h}:00 · ${n}`}><i style={{ height: pct((n / peak) * 100) }} />{h % 6 === 0 && <small>{h}</small>}</span>)}</div>
        <div className="ins-two">{d.models.length > 0 && <div><h3>{t('Models')}</h3>{bars(d.models)}</div>}{d.actions.length > 0 && <div><h3>{t('Actions')}</h3>{bars(d.actions)}</div>}</div>
        <p className="hint">{t('Counted on this computer when you open this view. Nothing is sent anywhere.')}</p></div>}
    </Dialog>
  )
}

export function CheatSheet({ onClose }: { onClose: () => void }) {
  const { settings, go } = useApp()
  const [q, setQ] = useState('')
  const by = useMemo(() => GROUPS.map((g) => [g, Object.entries(COMMANDS).filter(([, c]) => c.group === g)] as const), [])
  const fits = (l: string, k: string) => `${t(l)} ${k}`.toLowerCase().includes(q.trim().toLowerCase())
  return (
    <Dialog wide title={t('All shortcuts')} onClose={onClose} footer={<Button icon="keyboard" onClick={() => go('settings', 'shortcuts')}>{t('Change shortcuts')}</Button>}>
      <div className="bar-row"><input className="grow" autoFocus data-autofocus="" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('Find a shortcut')} aria-label={t('Find a shortcut')} /></div>
      <div className="sheet">{by.map(([g, l]) => { const shown = l.filter(([id, c]) => fits(c.label, settings.shortcuts[id] ?? '')); return shown.length > 0 && <section key={g}><h3>{t(g)}</h3><dl>{shown.map(([id, c]) => <div key={id}><dt>{t(c.label)}</dt><dd>{settings.shortcuts[id] ? <kbd>{settings.shortcuts[id]}</kbd> : '—'}</dd></div>)}</dl></section> })}
        {!q && <section><h3>{t('Mouse')}</h3><dl><div><dt>{t('Zoom')}</dt><dd><kbd>Ctrl</kbd> + {t('wheel')}</dd></div></dl></section>}</div>
    </Dialog>
  )
}
