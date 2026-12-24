import { useEffect, useRef, useState } from 'react'
import { t } from '../lib/i18n'
import { call, on } from '../lib/ipc'
import { COMMANDS } from '../lib/commands'
import { ending, interruptTalk, startTalk, stopTalk, typeTalk, useVoiceServices, useVoiceState, type Talk } from '../lib/voice'
import { botName, useApp } from '../store/app'
import { Emblem, Icon } from './Icon'
import { Markdown } from './Markdown'
import { Dialogs } from './Dialogs'
import { Button, cx, IconButton } from './ui'
import { Tips } from './Tips'

const words = (talk: Talk) => ({ listening: t('Listening'), thinking: t('Thinking'), speaking: t('Speaking'), off: '' })[talk]

/** The question and the answer to it. An answer to an earlier question is never shown beside a new one. */
function useTurn() {
  const { talk, heard, lead, since, state } = useVoiceState()
  const { messages } = useApp()
  const last = messages.at(-1), mine = last?.role === 'assistant' && last.id > since ? last : undefined
  const text = mine && lead?.id === mine.id ? mine.content.slice(0, lead.shown) : mine?.content
  const act = mine?.tools.findLast((x) => x.status === 'running' || x.status === 'waiting')
  return { talk, heard, text: talk === 'listening' ? undefined : text, writing: talk === 'thinking' && state === 'working' && !heard, act: act?.title, switched: mine?.tools.find((x) => x.name === 'switch_model')?.result }
}

function Log({ turn }: { turn: ReturnType<typeof useTurn> }) {
  const { settings } = useApp()
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => { const b = box.current; if (b) b.scrollTop = b.scrollHeight }, [turn.text, turn.heard])
  return (
    <div className="talk-log" ref={box} tabIndex={0} role="log" aria-label={t('Conversation')}>
      {turn.talk !== 'listening' && turn.heard && <p className="talk-me">{turn.heard}</p>}
      {turn.writing && <p className="talk-me soft" role="status">{t('Writing down what you said…')}</p>}
      {turn.act && <p className="talk-act"><span className="spinner" />{t(turn.act)}</p>}
      {turn.text && <div className="talk-it"><b>{botName(settings)}</b><Markdown text={turn.text} /></div>}
    </div>
  )
}
function Orb({ talk, size }: { talk: Talk; size: number }) {
  const level = useVoiceState((s) => s.level)
  return (
    <button id="talk-orb" type="button" className="talk-orb" style={{ '--level': level } as React.CSSProperties} aria-label={talk === 'speaking' ? t('Interrupt') : talk === 'listening' ? t('Send now') : talk === 'off' ? t('Talk with NEXUS') : words(talk)} onClick={() => (talk === 'off' ? startTalk() : interruptTalk())}>
      <i /><i /><i /><Icon name={talk === 'speaking' ? 'speaker' : talk === 'thinking' ? 'brain' : 'mic'} size={size} stroke={1.4} />
    </button>
  )
}

/** A spoken conversation over the whole window: NEXUS listens, answers aloud and listens again. */
export function TalkView() {
  const turn = useTurn(), { talk } = turn
  const running = talk !== 'off'
  useEffect(() => {
    if (!running) return
    const h = (e: KeyboardEvent) => {
      // A question about an action is answered first.
      if (document.querySelector('dialog[open]')) return
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); stopTalk() }
      if (e.key === ' ' && !(e.target as HTMLElement).closest('button')) { e.preventDefault(); interruptTalk() }
    }
    window.addEventListener('keydown', h, true)
    document.getElementById('talk-orb')?.focus()
    return () => window.removeEventListener('keydown', h, true)
  }, [running])
  if (!running) return null
  const tip = { listening: t('Speak now. A short pause sends it.'), thinking: t('One moment.'), speaking: t('Press the circle to interrupt.'), off: '' }[talk]
  return (
    <div className={cx('talk', talk)} role="dialog" aria-modal="true" aria-label={t('Talk with NEXUS')}>
      <Orb talk={talk} size={46} />
      <h2 role="status">{words(talk)}</h2><p className="talk-tip">{tip}</p>
      <Log turn={turn} />
      <button type="button" className="btn" onClick={() => stopTalk()}><Icon name="close" size={14} />{t('End conversation')}<kbd>Esc</kbd></button>
    </div>
  )
}

const hide = () => void call('window_action', { action: 'hide' }).catch(() => {})

/** The small window for speaking while another program is open. It never takes the keyboard by itself. */
export function TalkPanel() {
  const { settings, active, approvals } = useApp()
  const turn = useTurn(), { talk } = turn
  const [text, set] = useState('')
  const was = useRef(false), over = useRef(false), typed = useRef('')
  typed.current = text
  useVoiceServices()
  useEffect(() => {
    const go = (id: string | null) => { if (id) setTimeout(() => COMMANDS[id]?.run(), 60) }
    void call<string | null>('pending_command').then(go).catch(() => {})
    return on<string>('run-command', go)
  }, [])
  // The window leaves with the end of the conversation, unless somebody is still using it.
  useEffect(() => {
    if (talk !== 'off') { was.current = true; return }
    if (!was.current) return
    was.current = false
    const h = setTimeout(() => { if (ending.by !== 'error' && !(ending.by === 'silence' && over.current) && !typed.current && useVoiceState.getState().talk === 'off') hide() }, 700)
    return () => clearTimeout(h)
  }, [talk])
  useEffect(() => {
    const h = (e: KeyboardEvent) => { if (e.key === 'Escape' && !document.querySelector('dialog[open]')) { if (useVoiceState.getState().talk === 'off') hide(); else stopTalk() } }
    window.addEventListener('keydown', h)
    return () => window.removeEventListener('keydown', h)
  }, [])
  const submit = (e: React.FormEvent) => { e.preventDefault(); if (!text.trim()) return; const q = text.trim(); set(''); void typeTalk(q) }
  const a = approvals[0]
  const answer = (allow: boolean, remember = false) => void call('approval_answer', { id: a.id, allow, remember })
  return (
    <div className={cx('talk-win panel f-main', talk)} onPointerEnter={() => { over.current = true }} onPointerLeave={() => { over.current = false }}>
      <header data-tauri-drag-region><Emblem size={26} /><b data-tauri-drag-region>{botName(settings).toUpperCase()}</b><em role="status">{talk === 'off' ? t('Paused') : words(talk)}</em><span className="grow" data-tauri-drag-region />
        <IconButton icon="external" size={16} label={t('Open in NEXUS')} onClick={() => { stopTalk(); void call('window_action', { action: active == null ? 'main' : `main/${active}` }); hide() }} />
        <IconButton icon="close" size={14} label={t('Close')} onClick={() => { stopTalk(); hide() }} /></header>
      {a ? (
        <div className="talk-ask" role="alertdialog" aria-label={t('Allow this action?')}>
          <b><Icon name={a.risk === 'danger' ? 'alert' : 'shield'} size={18} />{t(a.title)}</b>
          {a.preview && <pre>{a.preview}</pre>}
          {a.reason && <p>{a.reason}</p>}
          <div><Button onClick={() => answer(false)}>{t('Do not allow')}</Button>{a.remember && <Button onClick={() => answer(true, true)}>{a.remember === 'group' ? t('Allow all steps') : t('Allow in this conversation')}</Button>}<Button tone={a.risk === 'danger' ? 'danger' : 'primary'} onClick={() => answer(true)}>{t('Allow once')}</Button></div>
        </div>
      ) : <div className="talk-mid"><Orb talk={talk} size={26} />{turn.heard || turn.text || turn.writing || turn.act ? <Log turn={turn} /> : <p className="talk-tip">{talk === 'listening' ? t('Speak now. A short pause sends it.') : t('Press the circle and speak, or type below.')}</p>}</div>}
      <form onSubmit={submit}>
        <input value={text} onChange={(e) => set(e.target.value)} placeholder={t('Or type here…')} aria-label={t('Message to NEXUS')} />
        {talk === 'off' ? <Button icon="mic" onClick={startTalk}>{t('Talk')}</Button> : <Button icon="stop" onClick={() => { if (active != null) void call('chat_cancel', { conversation: active }); stopTalk() }}>{t('Stop')}</Button>}
      </form>
      <Dialogs quiet /><Tips />
    </div>
  )
}
