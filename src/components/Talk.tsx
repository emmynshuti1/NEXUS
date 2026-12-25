import { getCurrentWindow } from '@tauri-apps/api/window'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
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
  const wrong = mine?.error ? (JSON.parse(mine.error) as { message: string }).message : undefined
  return { talk, heard, wrong, text: talk === 'listening' ? undefined : text, writing: talk === 'thinking' && state === 'working' && !heard, act: act?.title, switched: mine?.tools.find((x) => x.name === 'switch_model')?.result }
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
      {turn.wrong && <p className="talk-bad" role="alert">{turn.wrong}</p>}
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

/** The usual size, the most it grows to for an answer, and the round button it can shrink to. */
export const TALK = { w: 330, h: 150, most: 330, button: 64 }

/** Size and place of the small window. It grows with its content until the user gives it a size by hand. */
function useWindow(need: () => number, watch: unknown[]) {
  const scale = Math.min(1.5, Math.max(1, useApp((s) => s.settings.textScale) || 1))
  const [mini, setMini] = useState(false)
  const own = useRef(false), asked = useRef({ w: 0, h: 0 }), before = useRef<{ w: number; h: number } | null>(null), dragged = useRef(false)
  const size = useCallback((w: number, h: number) => {
    asked.current = { w, h }
    if (Math.abs(innerWidth - w) < 2 && Math.abs(innerHeight - h) < 2) return
    void call('talk_size', { width: w, height: h }).catch(() => {})
  }, [])
  const usual = useCallback(() => { own.current = false; void call('talk_keep', { ownSize: false }).catch(() => {}); size(TALK.w * scale, TALK.h * scale) }, [scale, size])
  const shrink = useCallback((to: boolean) => {
    if (to) { before.current = { w: innerWidth, h: innerHeight }; setMini(true); size(TALK.button, TALK.button); return }
    setMini(false)
    const b = before.current ?? { w: TALK.w * scale, h: TALK.h * scale }
    size(b.w, b.h)
  }, [scale, size])
  useEffect(() => {
    let h = 0
    const keep = () => { clearTimeout(h); h = window.setTimeout(() => { if (dragged.current) { dragged.current = false; void call('talk_keep', { ownSize: own.current }).catch(() => {}) } }, 350) }
    // A size nobody asked for was made by hand, or remembered from last time.
    const resized = () => { const a = asked.current; if (!mini && innerWidth > 120 && (Math.abs(innerWidth - a.w) > 3 || Math.abs(innerHeight - a.h) > 3) && (a.w || Math.abs(innerWidth - TALK.w) > 3)) { own.current = true; dragged.current = true; keep() } }
    const moved = on('tauri://move', keep)
    window.addEventListener('resize', resized)
    return () => { clearTimeout(h); moved(); window.removeEventListener('resize', resized) }
  }, [mini])
  useLayoutEffect(() => {
    if (own.current || mini || document.hidden) return
    const h = Math.round(Math.min(TALK.most * scale, Math.max(TALK.h * scale, need())))
    // During a conversation it only grows, so that it does not jump about.
    if (h > innerHeight + 4 || useVoiceState.getState().talk === 'off') size(TALK.w * scale, h)
  }, [...watch, mini, scale]) // eslint-disable-line react-hooks/exhaustive-deps
  const drag = useCallback(() => { dragged.current = true; void getCurrentWindow().startDragging().catch(() => {}) }, [])
  return { mini, shrink, drag, usual }
}
/** Takes hold of the window wherever there is nothing to press or to select. A press without movement stays a click. */
function useGrab(drag: () => void, all = false) {
  const from = useRef<{ x: number; y: number } | null>(null), moved = useRef(false)
  return {
    onPointerDown: (e: React.PointerEvent) => { moved.current = false; if (e.button === 0 && (all || !(e.target as HTMLElement).closest('button,input,textarea,a,pre,.talk-it,.talk-me,.talk-bad,.toast'))) from.current = { x: e.screenX, y: e.screenY } },
    onPointerMove: (e: React.PointerEvent) => { const f = from.current; if (f && e.buttons === 1 && Math.hypot(e.screenX - f.x, e.screenY - f.y) > 3) { from.current = null; moved.current = true; drag() } },
    onPointerUp: () => { from.current = null },
    onClickCapture: (e: React.MouseEvent) => { if (moved.current) { e.stopPropagation(); e.preventDefault(); moved.current = false } },
  }
}

/** The small window for speaking while another program is open. It never takes the keyboard by itself. */
export function TalkPanel() {
  const { settings, active, approvals } = useApp()
  const turn = useTurn(), { talk } = turn
  const [text, set] = useState('')
  const was = useRef(false), over = useRef(false), typed = useRef('')
  typed.current = text
  useVoiceServices()
  const a = approvals[0]
  const body = useRef<HTMLDivElement>(null)
  const need = () => { const b = body.current; if (!b) return 0; const log = b.querySelector<HTMLElement>('.talk-log'); return innerHeight - b.clientHeight + (log ? Math.max(62, log.scrollHeight + 10) : a ? b.scrollHeight : 62) }
  const win = useWindow(need, [turn.text, turn.heard, turn.wrong, turn.act, turn.writing, a?.id, talk])
  const grab = useGrab(win.drag), whole = useGrab(win.drag, true)
  const small = useRef(win.mini)
  small.current = win.mini
  useEffect(() => {
    const go = (id: string | null) => { if (id) setTimeout(() => COMMANDS[id]?.run(), 60) }
    void call<string | null>('pending_command').then(go).catch(() => {})
    return on<string>('run-command', go)
  }, [])
  // A question about an action cannot be answered on the round button.
  useEffect(() => { if (a && small.current) win.shrink(false) }, [a]) // eslint-disable-line react-hooks/exhaustive-deps
  // The window leaves with the end of the conversation, unless somebody is still using it or keeps it as a button.
  useEffect(() => {
    if (talk !== 'off') { was.current = true; return }
    if (!was.current) return
    was.current = false
    const h = setTimeout(() => { if (ending.by !== 'error' && !small.current && !(ending.by === 'silence' && over.current) && !typed.current && useVoiceState.getState().talk === 'off') hide() }, 700)
    return () => clearTimeout(h)
  }, [talk])
  const shut = () => { stopTalk(); if (small.current) win.shrink(false); hide() }
  useEffect(() => {
    const h = (e: KeyboardEvent) => { if (e.key === 'Escape' && !document.querySelector('dialog[open]')) { if (useVoiceState.getState().talk === 'off') shut(); else stopTalk() } }
    window.addEventListener('keydown', h)
    return () => window.removeEventListener('keydown', h)
  }) // eslint-disable-line react-hooks/exhaustive-deps
  const submit = (e: React.FormEvent) => { e.preventDefault(); if (!text.trim()) return; const q = text.trim(); set(''); void typeTalk(q) }
  const answer = (allow: boolean, remember = false) => void call('approval_answer', { id: a.id, allow, remember })
  if (win.mini) {
    return <div className={cx('talk-mini', talk)} {...whole}>
      <button type="button" className="talk-orb" style={{ '--level': 0.2 } as React.CSSProperties} aria-label={`${t('Show the window')}${talk === 'off' ? '' : `, ${words(talk)}`}`} title={t('Show the window')} data-tip={t('Drag it anywhere. Click to open it again.')} onClick={() => win.shrink(false)}><i /><i /><i /><Icon name={talk === 'speaking' ? 'speaker' : talk === 'thinking' ? 'brain' : 'mic'} size={22} stroke={1.5} /></button>
    </div>
  }
  return (
    <div className={cx('talk-win', talk)} onPointerEnter={() => { over.current = true }} onPointerLeave={() => { over.current = false }} {...grab}>
      <header onDoubleClick={(e) => { if (!(e.target as HTMLElement).closest('button')) win.usual() }} title={t('Drag to move')}><Emblem size={20} /><em role="status">{talk === 'off' ? botName(settings) : words(talk)}</em><span className="grow" />
        <IconButton icon="external" size={14} label={t('Open in NEXUS')} onClick={() => { stopTalk(); void call('window_action', { action: active == null ? 'main' : `main/${active}` }); hide() }} />
        <IconButton icon="min" size={13} label={t('Shrink to a button')} tip={t('NEXUS stays on the screen as a small round button and goes on listening and speaking.')} onClick={() => win.shrink(true)} />
        <IconButton icon="close" size={12} label={t('Close')} onClick={shut} /></header>
      {a ? (
        <div ref={body} className="talk-ask" role="alertdialog" aria-label={t('Allow this action?')}>
          <b><Icon name={a.risk === 'danger' ? 'alert' : 'shield'} size={18} />{t(a.title)}</b>
          {a.preview && <pre>{a.preview}</pre>}
          {a.reason && <p>{a.reason}</p>}
          <div><Button onClick={() => answer(false)}>{t('Do not allow')}</Button>{a.remember && <Button onClick={() => answer(true, true)}>{a.remember === 'group' ? t('Allow all steps') : t('Allow in this conversation')}</Button>}<Button tone={a.risk === 'danger' ? 'danger' : 'primary'} onClick={() => answer(true)}>{t('Allow once')}</Button></div>
        </div>
      ) : <div ref={body} className="talk-mid"><Orb talk={talk} size={20} />{turn.heard || turn.text || turn.writing || turn.act || turn.wrong ? <Log turn={turn} /> : <p className="talk-tip">{talk === 'listening' ? t('Speak now. A short pause sends it.') : t('Press the circle and speak, or type below.')}</p>}</div>}
      <form onSubmit={submit}>
        <input value={text} onChange={(e) => set(e.target.value)} placeholder={t('Or type here…')} aria-label={t('Message to NEXUS')} />
        {text.trim() ? <IconButton icon="send" size={17} type="submit" className="talk-go" label={t('Send')} /> : talk !== 'off' && <IconButton icon="stop" size={15} className="talk-go" label={t('Stop')} onClick={() => { if (active != null) void call('chat_cancel', { conversation: active }); stopTalk() }} />}
      </form>
      <Dialogs quiet /><Tips />
    </div>
  )
}
