import { getCurrentWindow } from '@tauri-apps/api/window'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { t } from '../lib/i18n'
import { call, on, toError } from '../lib/ipc'
import { COMMANDS } from '../lib/commands'
import { cancelDictation, dictate, dictating, endDictation, ending, interruptTalk, detectLanguage, startTalk, stopTalk, typeTalk, useVoiceServices, useVoiceState, type Talk } from '../lib/voice'
import { botName, useApp } from '../store/app'
import { Emblem, Icon } from './Icon'
import { Markdown } from './Markdown'
import { Dialogs } from './Dialogs'
import { Button, cx, IconButton } from './ui'
import { Tips } from './Tips'

/** What the small window says about itself. It says “Listening” only while the microphone is really open. */
const words = (talk: Talk, opening = false) => (talk === 'listening' && opening ? t('One moment…') : { listening: t('Listening'), thinking: t('Thinking'), speaking: t('Speaking'), off: '' }[talk])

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
  const level = useVoiceState((s) => s.level), voice = useVoiceState((s) => s.voice), opening = useVoiceState((s) => s.state === 'opening')
  const label = talk === 'speaking' ? t('Interrupt') : talk === 'listening' ? (voice ? t('Send now') : t('Close the microphone')) : talk === 'off' ? t('Talk with NEXUS') : words(talk)
  return (
    <button id="talk-orb" type="button" className={cx('talk-orb', voice && 'hears', opening && 'opens')} style={{ '--level': voice ? level : 0 } as React.CSSProperties} title={label} aria-label={label} onClick={() => (talk === 'off' ? startTalk() : interruptTalk())}>
      <i /><i /><i /><Icon name={talk === 'speaking' ? 'speaker' : talk === 'thinking' ? 'brain' : 'mic'} size={size} stroke={1.4} />
    </button>
  )
}

/** A spoken conversation over the whole window: NEXUS listens, answers aloud and listens again. */
export function TalkView() {
  const turn = useTurn(), { talk } = turn
  const running = talk !== 'off', opening = useVoiceState((s) => s.state === 'opening'), voice = useVoiceState((s) => s.voice)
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
  const tip = { listening: opening ? t('The microphone is being opened.') : voice ? t('I hear you. A short pause sends it.') : t('Speak now. A short pause sends it.'), thinking: t('One moment.'), speaking: t('Press the circle to interrupt.'), off: '' }[talk]
  return (
    <div className={cx('talk', talk)} role="dialog" aria-modal="true" aria-label={t('Talk with NEXUS')}>
      <Orb talk={talk} size={46} />
      <h2 role="status">{words(talk, opening)}</h2><p className="talk-tip">{tip}</p>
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

/** Spoken words are written into the program in front, sentence by sentence. */
function Dictate({ done }: { done: (why: string) => void }) {
  const { level, state } = useVoiceState(), { settings, save, fail } = useApp()
  const [text, set] = useState(''), [busy, setBusy] = useState(0)
  const begin = useCallback(() => {
    set('')
    void dictate(async (said) => {
      setBusy((n) => n + 1)
      try { const x = await call<string>('dictated', { text: said }); set((old) => `${old} ${x}`.trim().slice(-600)) }
      catch (e) { set((old) => `${old} ${said}`.trim()); void navigator.clipboard?.writeText(said).catch(() => {}); fail({ ...toError(e), message: `${toError(e).message} ${t('Your words are on the clipboard.')}` }); endDictation() }
      finally { setBusy((n) => n - 1) }
    }, done)
  }, [done, fail])
  useEffect(() => { const first = setTimeout(begin, 30), again = () => { if (dictating()) endDictation(); else begin() }; window.addEventListener('nexus-dictate', again); return () => { clearTimeout(first); window.removeEventListener('nexus-dictate', again); cancelDictation() } }, [begin])
  const on = state === 'listening' || state === 'opening', voice = useVoiceState((s) => s.voice)
  return <><div className="talk-mid" data-grow=""><button type="button" className={cx('talk-orb', voice && 'hears', state === 'opening' && 'opens')} style={{ '--level': voice ? level : 0 } as React.CSSProperties} aria-label={on ? t('Stop') : t('Dictate')} onClick={() => (on ? endDictation() : begin())}><i /><i /><i /><Icon name={on ? 'mic' : 'edit'} size={20} stroke={1.4} /></button>
    <div className="talk-log" tabIndex={0} role="log" aria-label={t('Written so far')}>{text ? <p className="talk-me">{text}</p> : <p className="talk-tip">{state === 'listening' ? t('Speak. Every pause writes a sentence where your cursor is.') : t('One moment.')}</p>}{busy > 0 && <p className="talk-act"><span className="spinner" />{t('Writing…')}</p>}</div></div>
    <footer className="talk-foot"><label><input type="checkbox" checked={settings.dictationClean} onChange={(e) => void save({ dictationClean: e.target.checked })} />{t('Without “um”, with punctuation')}</label></footer></>
}

const WISHES: [string, string, string][] = [
  ['Correct', 'check', 'Correct spelling, grammar and punctuation. Change nothing else.'], ['Clearer', 'bolt', 'Rewrite it so that it is clear and easy to read. Keep the meaning and the length.'], ['Shorter', 'chevronUp', 'Make it about half as long and keep what matters.'],
  ['Friendlier', 'heart', 'Rewrite it in a warm, friendly tone.'], ['More formal', 'document', 'Rewrite it in a polite, professional tone.'], ['Translate', 'globe', ''], ['Reply', 'chat', 'Write a fitting reply to this message, in its language, from the point of view of the person who received it.'], ['Explain', 'info', 'Explain in simple words what this means, in the language of the user of this computer.'], ['Summarise', 'list', 'Summarise it in a few points.'],
]
/** Works on the text that was marked in another program and puts the result back. */
function Write({ shut }: { shut: () => void }) {
  const { settings, fail, toast } = useApp()
  const [m, setM] = useState<{ text: string; program: string; window: number } | null>(null), [wish, setWish] = useState(''), [out, setOut] = useState<string | null>(null), [last, setLast] = useState(''), [busy, setBusy] = useState(false)
  const run = useRef(0)
  useEffect(() => { const load = () => { run.current++; setOut(null); setWish(''); setBusy(false); void call<typeof m>('helper_marked').then(setM).catch(fail) }; load(); window.addEventListener('nexus-write', load); return () => window.removeEventListener('nexus-write', load) }, [fail])
  const work = (w: string) => { const mine = ++run.current; setLast(w); setBusy(true); setOut(null); call<string>('helper_work', { wish: w, text: m?.text ?? '' }).then((x) => mine === run.current && setOut(x)).catch((e) => mine === run.current && fail(e)).finally(() => mine === run.current && setBusy(false)) }
  // A text in the language of the user is translated into English, any other one into theirs.
  const translate = () => { const own = settings.language, lang = detectLanguage(m!.text, own).lang, to = lang === own ? (own === 'en' ? 'French' : 'English') : new Intl.DisplayNames(['en'], { type: 'language' }).of(own); work(`Translate it into ${to}.`) }
  const put = () => void call<string>('helper_put', { text: out, window: m?.window ?? 0 }).then(shut).catch((e) => { void navigator.clipboard?.writeText(out ?? ''); fail({ ...toError(e), message: `${toError(e).message} ${t('The text is on the clipboard.')}` }) })
  if (!m) return <div className="talk-mid" data-grow=""><span className="spinner" /></div>
  return <div className="talk-write" data-grow="">
    {m.text ? <blockquote title={m.program}>{m.text.slice(0, 400)}</blockquote> : <p className="talk-tip">{t('Nothing is marked. Say what NEXUS should write, and it appears at your cursor.')}</p>}
    {busy ? <p className="talk-act"><span className="spinner" />{t('Working on it…')}</p> : out != null ? <><div className="talk-out" tabIndex={0}>{out}</div><div className="talk-do"><Button tone="primary" icon="check" onClick={put}>{m.text ? t('Replace') : t('Insert')}</Button><Button icon="copy" onClick={() => { void navigator.clipboard.writeText(out); toast(t('Copied')) }}>{t('Copy')}</Button><IconButton icon="refresh" size={15} label={t('Again')} onClick={() => work(last)} /><IconButton icon="chevronLeft" size={14} label={t('Back')} onClick={() => setOut(null)} /></div></>
      : m.text && <div className="talk-wishes">{WISHES.map(([l, icon, w]) => <button key={l} type="button" onClick={() => (w ? work(w) : translate())}><Icon name={icon} size={14} />{t(l)}</button>)}</div>}
    <form onSubmit={(e) => { e.preventDefault(); if (wish.trim()) work(wish.trim()) }}><input value={wish} onChange={(e) => setWish(e.target.value)} placeholder={m.text ? t('Or say what to change…') : t('For example: a polite email that asks for a day off')} aria-label={t('What NEXUS should do')} /><IconButton icon="send" size={17} type="submit" className="talk-go" label={t('Go')} disabled={!wish.trim()} /></form>
  </div>
}

type Mode = 'talk' | 'dictate' | 'write'
/** The small window for speaking while another program is open. It never takes the keyboard by itself. */
export function TalkPanel() {
  const [mode, setMode] = useState<Mode>('talk')
  const { settings, active, approvals } = useApp()
  const turn = useTurn(), { talk } = turn
  const [text, set] = useState('')
  const was = useRef(false), over = useRef(false), typed = useRef('')
  typed.current = text
  useVoiceServices()
  const a = approvals[0]
  const body = useRef<HTMLDivElement>(null), [grown, setGrown] = useState(0)
  const need = () => { const b = body.current ?? document.querySelector<HTMLElement>('[data-grow]'); if (!b) return 0; if (b.classList.contains('talk-write')) return innerHeight - b.clientHeight + b.scrollHeight + 4; const log = b.querySelector<HTMLElement>('.talk-log'); return innerHeight - b.clientHeight + (log ? Math.max(62, log.scrollHeight + 10) : a ? b.scrollHeight : 62) }
  const win = useWindow(need, [turn.text, turn.heard, turn.wrong, turn.act, turn.writing, a?.id, talk, mode, grown])
  const grab = useGrab(win.drag), whole = useGrab(win.drag, true)
  const opening = useVoiceState((s) => s.state === 'opening'), voice = useVoiceState((s) => s.voice)
  /** The window has just appeared. */ const fresh = useRef(true)
  const small = useRef(win.mini), current = useRef<Mode>(mode)
  current.current = mode
  small.current = win.mini
  useEffect(() => {
    const go = (id: string | null) => {
      if (!id) return
      if (small.current) win.shrink(false)
      if (id === 'dictateAnywhere') { stopTalk(); if (current.current === 'dictate') window.dispatchEvent(new Event('nexus-dictate')); setMode('dictate'); return }
      if (id === 'writeTools') { stopTalk(); endDictation(); if (current.current === 'write') window.dispatchEvent(new Event('nexus-write')); setMode('write'); return }
      endDictation()
      setMode('talk')
      const first = fresh.current
      fresh.current = false
      // Whoever prefers it opens the window first and the microphone with the round button.
      if (id === 'conversationMode' && first && !useApp.getState().settings.talkListens) return
      setTimeout(() => COMMANDS[id]?.run(), 60)
    }
    void call<string | null>('pending_command').then(go).catch(() => {})
    const offs = [on<string>('run-command', go), on('left', () => { fresh.current = true; setMode('talk') })]
    return () => offs.forEach((f) => f())
  }, []) // eslint-disable-line react-hooks/exhaustive-deps
  // What the other two uses of this window show changes by itself.
  useEffect(() => { if (mode === 'talk') return; const o = new MutationObserver(() => setGrown((n) => n + 1)), el = document.querySelector('.talk-win'); if (el) o.observe(el, { childList: true, subtree: true, characterData: true }); return () => o.disconnect() }, [mode])
  const finished = useCallback((why: string) => { if (why !== 'error') setTimeout(() => { if (!dictating() && current.current === 'dictate') { setMode('talk'); hide() } }, 1600) }, [])
  // A question about an action cannot be answered on the round button.
  useEffect(() => { if (a && small.current) win.shrink(false) }, [a]) // eslint-disable-line react-hooks/exhaustive-deps
  // The window leaves with the end of the conversation, unless somebody is still using it or keeps it as a button.
  useEffect(() => {
    if (talk !== 'off') { was.current = true; return }
    if (!was.current) return
    was.current = false
    const h = setTimeout(() => { if (ending.by !== 'error' && ending.by !== 'pause' && !small.current && !(ending.by === 'silence' && over.current) && !typed.current && useVoiceState.getState().talk === 'off') hide() }, 700)
    return () => clearTimeout(h)
  }, [talk])
  const shut = () => { stopTalk(); cancelDictation(); setMode('talk'); if (small.current) win.shrink(false); hide() }
  useEffect(() => {
    const h = (e: KeyboardEvent) => { if (e.key === 'Escape' && !document.querySelector('dialog[open]')) { if (useVoiceState.getState().talk === 'off') shut(); else stopTalk() } }
    window.addEventListener('keydown', h)
    return () => window.removeEventListener('keydown', h)
  })  
  const submit = (e: React.FormEvent) => { e.preventDefault(); if (!text.trim()) return; const q = text.trim(); set(''); void typeTalk(q) }
  const answer = (allow: boolean, remember = false) => void call('approval_answer', { id: a.id, allow, remember })
  if (win.mini) {
    return <div className={cx('talk-mini', talk)} {...whole}>
      <button type="button" className="talk-orb" style={{ '--level': 0.2 } as React.CSSProperties} aria-label={`${t('Show the window')}${talk === 'off' ? '' : `, ${words(talk)}`}`} title={t('Show the window')} data-tip={t('Drag it anywhere. Click to open it again.')} onClick={() => win.shrink(false)}><i /><i /><i /><Icon name={talk === 'speaking' ? 'speaker' : talk === 'thinking' ? 'brain' : 'mic'} size={22} stroke={1.5} /></button>
    </div>
  }
  return (
    <div className={cx('talk-win', talk)} onPointerEnter={() => { over.current = true }} onPointerLeave={() => { over.current = false }} {...grab}>
      <header onDoubleClick={(e) => { if (!(e.target as HTMLElement).closest('button')) win.usual() }} title={t('Drag to move')}><Emblem size={20} /><em role="status">{mode === 'dictate' ? t('Dictate') : mode === 'write' ? t('Writing help') : talk === 'off' ? botName(settings) : words(talk, opening)}</em><span className="grow" />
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
      ) : mode === 'dictate' ? <Dictate done={finished} /> : mode === 'write' ? <Write shut={shut} /> : <div ref={body} className="talk-mid"><Orb talk={talk} size={20} />{turn.heard || turn.text || turn.writing || turn.act || turn.wrong ? <Log turn={turn} /> : <p className="talk-tip">{talk === 'listening' ? (opening ? t('The microphone is being opened.') : voice ? t('I hear you. A short pause sends it.') : t('Speak now. A short pause sends it.')) : t('Press the circle and speak, or type below.')}</p>}</div>}
      {mode === 'talk' && <form onSubmit={submit}>
        <input value={text} onChange={(e) => set(e.target.value)} placeholder={t('Or type here…')} aria-label={t('Message to NEXUS')} />
        {text.trim() ? <IconButton icon="send" size={17} type="submit" className="talk-go" label={t('Send')} /> : talk !== 'off' && <IconButton icon="stop" size={15} className="talk-go" label={t('Stop')} onClick={() => { if (active != null) void call('chat_cancel', { conversation: active }); stopTalk() }} />}
      </form>}
      <Dialogs quiet /><Tips />
    </div>
  )
}
