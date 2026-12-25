import { useEffect, useRef, useState } from 'react'
import { create } from 'zustand'
import { t } from '../lib/i18n'
import { call, on } from '../lib/ipc'
import { useApp } from '../store/app'
import { Icon } from './Icon'
import { Markdown } from './Markdown'
import { Button, Dialog, Empty } from './ui'

export interface MeetingState { phase: 'off' | 'listening' | 'writing' | 'done'; started: number; lines: { at: number; me: boolean; text: string }[]; summary: string; note: number | null; warning: string | null }
export const useMeeting = create<MeetingState>(() => ({ phase: 'off', started: 0, lines: [], summary: '', note: null, warning: null }))
const clock = (s: number) => `${s >= 3600 ? `${Math.floor(s / 3600)}:` : ''}${String(Math.floor((s % 3600) / 60)).padStart(2, '0')}:${String(Math.floor(s % 60)).padStart(2, '0')}`
const act = (what: string) => call('meeting_do', { what }).catch(useApp.getState().fail)
/** Tasks in the notes: "- [ ] Anna: send the plan, until Friday". */
export const tasksIn = (md: string) => [...md.matchAll(/^\s*[-*] \[ \] (.+)$/gm)].map((m) => m[1].replace(/\*\*/g, '').trim()).filter(Boolean)

function useElapsed(since: number, on: boolean) {
  const [, tick] = useState(0)
  useEffect(() => { if (!on) return; const h = setInterval(() => tick((n) => n + 1), 1000); return () => clearInterval(h) }, [on])
  return since ? Math.max(0, (Date.now() - since) / 1000) : 0
}
/** Mounted once. While NEXUS listens, every screen says so. */
export function MeetingBanner() {
  const m = useMeeting(), open = useApp((s) => s.open), time = useElapsed(m.started, m.phase === 'listening')
  useEffect(() => { void call<MeetingState>('meeting_state').then((s) => s && useMeeting.setState(s)).catch(() => {}); return on<MeetingState>('meeting', (s) => useMeeting.setState(s)) }, [])
  if (m.phase !== 'listening' && m.phase !== 'writing') return null
  return <div className="mic-banner meeting" role="status"><Icon name="mic" size={15} />{m.phase === 'listening' ? `${t('NEXUS takes notes of what is said')} · ${clock(time)}` : t('Writing the meeting notes…')}<button type="button" onClick={() => open({ kind: 'meeting' })}>{t('Show')}</button>{m.phase === 'listening' && <button type="button" onClick={() => void act('stop')}>{t('Stop')}</button>}</div>
}

export function MeetingDialog({ onClose }: { onClose: () => void }) {
  const m = useMeeting(), { open, close, toast, settings, fail, loadTasks } = useApp(), time = useElapsed(m.started, m.phase === 'listening')
  const box = useRef<HTMLDivElement>(null), tasks = tasksIn(m.summary), [added, setAdded] = useState(false)
  useEffect(() => { const b = box.current; if (b) b.scrollTop = b.scrollHeight }, [m.lines.length])
  const add = async () => { try { for (const title of tasks.slice(0, 30)) await call('task_add', { title: title.slice(0, 200), detail: t('From meeting notes'), due: null }); setAdded(true); await loadTasks(); toast(t('{n} tasks added.', { n: tasks.length }), 'ok') } catch (e) { fail(e) } }
  const foot = m.phase === 'off' ? <><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="primary" icon="mic" data-autofocus="" onClick={() => void act('start')}>{t('Start taking notes')}</Button></>
    : m.phase === 'listening' ? <><Button tone="quiet" onClick={() => open({ kind: 'confirm', title: t('Throw these notes away?'), body: t('What was written down so far is deleted.'), action: t('Throw away'), danger: true, run: () => void act('discard') })}>{t('Throw away')}</Button><Button onClick={onClose}>{t('Go on in the background')}</Button><Button tone="primary" icon="stop" onClick={() => void act('stop')}>{t('Stop and sum up')}</Button></>
    : m.phase === 'done' ? <>{tasks.length > 0 && <Button icon="checkbox" disabled={added} onClick={() => void add()}>{t('Add {n} tasks', { n: tasks.length })}</Button>}<Button icon="copy" onClick={() => { void navigator.clipboard.writeText(m.summary); toast(t('Copied')) }}>{t('Copy')}</Button><Button icon="document" onClick={() => { close(); open({ kind: 'workspace', tab: 'notes' }) }}>{t('Open in my notes')}</Button><Button tone="primary" onClick={() => { void act('discard'); onClose() }}>{t('Done')}</Button></> : <Button onClick={onClose}>{t('Close')}</Button>
  return (
    <Dialog title={t('Meeting notes')} wide onClose={onClose} footer={foot}>
      {m.phase === 'off' && <div className="meet-start"><Icon name="mic" size={40} stroke={1.3} /><p>{t('NEXUS listens to your microphone and to the sound of this computer, for example a call in Teams, Zoom or the browser. It writes down who said what, and sums up decisions and tasks at the end.')}</p><ul><li><Icon name="check" size={14} />{t('The recording itself is never saved, only the words.')}</li><li><Icon name="check" size={14} />{t('Nobody joins your call, and the others see nothing.')}</li><li><Icon name="alert" size={14} />{t('Tell the others that you take notes with a machine. In many countries you have to.')}</li><li><Icon name="info" size={14} />{settings.sttEngine === 'local' ? t('The words are recognised on this computer.') : t('The words are recognised by the engine chosen in Settings, Voice.')}</li></ul></div>}
      {m.warning && <p className="note" role="alert"><Icon name="alert" size={18} /><span>{t(m.warning)}</span></p>}
      {m.phase === 'done' && m.summary && <div className="meet-sum"><Markdown text={m.summary} /></div>}
      {m.phase !== 'off' && <><h3 className="set-h">{m.phase === 'listening' ? <><i className="dot" /> {clock(time)}</> : t('Transcript')}</h3>
        <div ref={box} className="meet-lines" tabIndex={0} role="log" aria-label={t('Transcript')}>{m.lines.map((l, i) => <p key={i} className={l.me ? 'me' : ''}><time>{clock(l.at)}</time><b>{l.me ? settings.userName || t('You') : t('Others')}</b><span>{l.text}</span></p>)}{!m.lines.length && (m.phase === 'listening' ? <Empty icon="mic" title={t('Listening')}>{t('The first words appear after about half a minute.')}</Empty> : m.phase === 'writing' && <span className="spinner" />)}</div></>}
      {m.phase === 'writing' && <p className="hint"><span className="spinner" /> {t('Writing the meeting notes…')}</p>}
    </Dialog>
  )
}
