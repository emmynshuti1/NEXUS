import { memo, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { Spark } from '../components/charts'
import { Composer } from '../components/Composer'
import { QuickActions } from '../components/feeds'
import { Emblem, Icon } from '../components/Icon'
import { Markdown } from '../components/Markdown'
import { ModelPicker } from '../components/ModelPicker'
import { Button, cx, MenuButton, Panel, useSize, type MenuItem } from '../components/ui'
import { bytes, time, tokens } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Day, Message, ToolRecord } from '../lib/types'
import { speak } from '../lib/voice'
import { useApp } from '../store/app'

const opened = Date.now()
const COLLAPSED = 285

function Tools({ list }: { list: ToolRecord[] }) {
  if (!list.length) return null
  const icon = { running: '', waiting: 'shield', ok: 'check', error: 'alert', denied: 'stop' }
  const word = { running: t('Working'), waiting: t('Waiting for your approval'), ok: t('Done'), error: t('Failed'), denied: t('Declined') }
  return (
    <ul className="tools" aria-label={t('Actions')}>
      {list.map((x, i) => <li key={i} className={x.status}>{x.status === 'running' ? <span className="spinner" /> : <Icon name={icon[x.status]} size={14} stroke={2} />}<b>{t(x.title)}</b><span title={x.result || x.detail}>{x.detail}</span><em>{word[x.status]}</em></li>)}
    </ul>
  )
}

function Bubble({ m, last }: { m: Message; last: boolean }) {
  const { fail, toast, select, open } = useApp()
  const inner = useRef<HTMLDivElement>(null)
  const [tall, setTall] = useState(false)
  // Replies from earlier sessions open folded. A reply that arrives while you read stays open.
  const [shut, setShut] = useState(m.createdAt < opened)
  const live = m.status === 'streaming'
  const [clip, setClip] = useState(false)
  // Folding hides whole sections, so a folded reply still ends cleanly. Only a single huge block is cut and faded.
  useLayoutEffect(() => {
    const el = inner.current
    if (live || !el) return
    const blocks = [...el.querySelectorAll<HTMLElement>('.md > *:not(.md-card), .md-card > section')]
    blocks.forEach((b) => { b.hidden = false })
    const top = el.getBoundingClientRect().top
    const over = el.scrollHeight > COLLAPSED + 60
    setTall(over)
    const cut = over && shut ? blocks.findIndex((b) => b.getBoundingClientRect().bottom - top > COLLAPSED) : -1
    if (cut > 0) blocks.slice(cut).forEach((b) => { b.hidden = true })
    setClip(cut === 0)
  }, [m.content, live, shut])
  const err = m.error ? (JSON.parse(m.error) as { code: string; message: string }) : null
  const retry = () => void call('chat_regenerate', { message: m.id, provider: useApp.getState().picked?.provider ?? null, model: useApp.getState().picked?.model ?? null }).catch(fail)
  const items: MenuItem[] = [
    { label: t('Copy'), icon: 'copy', run: () => void navigator.clipboard.writeText(m.content).then(() => toast(t('Copied to the clipboard.'), 'ok')) },
    { label: t('Read aloud'), icon: 'speaker', run: () => speak(m.content) },
    { label: t('Regenerate'), icon: 'refresh', run: () => (last ? retry() : open({ kind: 'confirm', title: t('Regenerate this reply?'), body: t('This reply and all later messages will be replaced. Use a branch to keep them.'), action: t('Regenerate'), run: retry })) },
    { label: t('Branch from here'), icon: 'branch', run: () => void call<{ id: number }>('conversation_branch', { message: m.id }).then((c) => select(c.id)).then(() => toast(t('You are now in the branch.'), 'ok')).catch(fail) },
    { label: t('Save as note'), icon: 'document', run: () => void call('item_save', { kind: 'notes', item: { id: 0, title: m.content.split('\n')[0].replace(/[#*]/g, '').slice(0, 80) || 'NEXUS', body: m.content, updatedAt: 0 } }).then(() => toast(t('Saved to your notes.'), 'ok')).catch(fail) },
  ]
  const folded = clip && shut && !live
  const secs = m.latencyMs ? `${(m.latencyMs / 1000).toFixed(1)}s` : ''
  return (
    <article className={cx('msg bot', m.status)} aria-label={t('NEXUS at {time}', { time: time(m.createdAt) })}>
      <span className="avatar"><Emblem size={42} variant="avatar" /></span>
      <div className="bubble">
        <header><b>NEXUS</b><time>{time(m.createdAt)}</time></header>
        {!live && <MenuButton items={items} label={t('Message actions')} className="msg-menu"><Icon name="expand" size={12} stroke={2} /></MenuButton>}
        <Tools list={m.tools} />
        {m.reasoning && <details className="think"><summary>{live && !m.content ? t('Thinking...') : t('Reasoning')}</summary><p>{m.reasoning}</p></details>}
        <div ref={inner} className={cx('msg-body', folded && 'clip')} style={folded ? { maxHeight: COLLAPSED } : undefined}>
          {m.content ? <Markdown text={m.content} /> : live && !m.tools.length && <span className="typing" role="status" aria-label={t('NEXUS is thinking')}><i /><i /><i /></span>}
        </div>
        {err && (
          <div className="msg-err" role="alert"><Icon name="alert" size={18} /><span>{err.message}</span>
            {err.code === 'auth' || err.code === 'runtime_missing' || err.code === 'denied' ? <Button onClick={() => useApp.getState().go('settings', err.code === 'runtime_missing' ? 'local' : err.code === 'denied' ? 'privacy' : 'providers')}>{t('Open Settings')}</Button> : <Button icon="refresh" onClick={retry}>{t('Try again')}</Button>}
          </div>
        )}
        <footer>
          <span className={cx('state', m.status)}><i aria-hidden="true" />{live ? t('GENERATING') : m.status === 'error' ? t('FAILED') : m.status === 'cancelled' ? t('STOPPED') : t('GENERATED')}</span>
          {!live && <small title={[m.model, secs, m.tokensOut ? t('{n} tokens', { n: m.tokensOut }) : ''].filter(Boolean).join(' · ')}>• {time(m.createdAt)}</small>}
          {tall && !live && <button type="button" className="more" aria-expanded={!shut} onClick={() => setShut(!shut)}>{shut ? t('Show More') : t('Show Less')}<Icon name="chevronDown" size={11} stroke={2} style={shut ? undefined : { transform: 'rotate(180deg)' }} /></button>}
        </footer>
      </div>
    </article>
  )
}

function Mine({ m }: { m: Message }) {
  const { fail, toast } = useApp()
  const [edit, setEdit] = useState<string | null>(null)
  const items: MenuItem[] = [
    { label: t('Edit and resend'), icon: 'edit', run: () => setEdit(m.content) },
    { label: t('Copy'), icon: 'copy', run: () => void navigator.clipboard.writeText(m.content).then(() => toast(t('Copied to the clipboard.'), 'ok')) },
  ]
  const go = () => { if (edit?.trim()) void call('chat_edit', { message: m.id, text: edit }).then(() => setEdit(null)).catch(fail) }
  return (
    <article className={cx('msg me', edit != null && 'editing')} aria-label={t('You at {time}', { time: time(m.createdAt) })}>
      <span className="me-ic"><Icon name="user" size={24} /></span>
      <div className="me-tx">
        <header><b>{t('YOU')}</b><time>{time(m.createdAt)}</time></header>
        {edit != null ? (
          <div className="me-edit">
            <textarea autoFocus value={edit} rows={3} aria-label={t('Edit message')} onChange={(e) => setEdit(e.target.value)} onKeyDown={(e) => { if (e.key === 'Escape') setEdit(null); if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); go() } }} />
            <p>{t('Later messages will be replaced.')}</p>
            <Button onClick={() => setEdit(null)}>{t('Cancel')}</Button><Button tone="primary" onClick={go}>{t('Resend')}</Button>
          </div>
        ) : <p>{m.content}</p>}
        {m.attachments.length > 0 && <ul className="attached in">{m.attachments.map((a, i) => <li key={i}>{a.image ? <img src={`data:${a.image.mime};base64,${a.image.data}`} alt={a.name} /> : <Icon name="document" size={14} />}<span>{a.name}</span><small>{bytes(a.size, 0)}</small></li>)}</ul>}
      </div>
      <MenuButton items={items} label={t('Message actions')} className="msg-menu round"><Icon name="eye" size={17} /></MenuButton>
    </article>
  )
}
const Row = memo(({ m, last }: { m: Message; last: boolean }) => (m.role === 'user' ? <Mine m={m} /> : <Bubble m={m} last={last} />))

function Greeting({ at }: { at: number }) {
  const { ai, go, settings } = useApp()
  const none = ai.state === 'none'
  return (
    <article className="msg bot hello">
      <span className="avatar"><Emblem size={42} variant="avatar" /></span>
      <div className="bubble">
        <header><b>NEXUS</b><time>{time(at)}</time></header>
        <span className="msg-menu deco" aria-hidden="true"><Icon name="expand" size={12} stroke={2} /></span>
        <div className="msg-body"><div className="md">
          <p>{settings.userName ? t('Hello {name}! I\'m NEXUS, your AI assistant. I\'m here to help you with questions, analysis, planning, coding, and more.', { name: settings.userName }) : t('Hello! I\'m NEXUS, your AI assistant. I\'m here to help you with questions, analysis, planning, coding, and more.')}</p>
          {none ? <p>{t('Set up an AI model to begin. Commands such as /help already work.')} <button type="button" className="link" onClick={() => go('settings', 'local')}>{t('Set up a model')}</button></p> : <p>{t('What would you like to work on today?')}</p>}
        </div></div>
        <footer><span className={cx('state', none ? 'cancelled' : 'ok')}><i aria-hidden="true" />{none ? t('NO MODEL') : t('READY')}</span></footer>
      </div>
    </article>
  )
}

function Thread() {
  const { messages, hasMore, loadOlder, active, conversations } = useApp()
  const box = useRef<HTMLDivElement>(null)
  const stick = useRef(true)
  const [away, setAway] = useState(false)
  const first = messages[0]?.id
  const height = useRef(0)
  useLayoutEffect(() => { stick.current = true; setAway(false); const b = box.current!; b.scrollTop = b.scrollHeight }, [active])
  // Older messages are inserted above, so the visible text must not move.
  useLayoutEffect(() => { const b = box.current!; if (!stick.current && height.current && b.scrollHeight > height.current) b.scrollTop += b.scrollHeight - height.current; height.current = 0 }, [first])
  useLayoutEffect(() => { const b = box.current!; if (stick.current) b.scrollTop = b.scrollHeight }, [messages])
  useEffect(() => {
    const b = box.current!, inner = b.firstElementChild!
    const o = new ResizeObserver(() => { if (stick.current) b.scrollTop = b.scrollHeight })
    o.observe(inner)
    return () => o.disconnect()
  }, [])
  const scroll = () => { const b = box.current!; stick.current = b.scrollHeight - b.scrollTop - b.clientHeight < 60; setAway(!stick.current) }
  const c = conversations.find((x) => x.id === active)
  return (
    <>
      <div ref={box} className="thread" onScroll={scroll} role="log" aria-label={t('Conversation')} tabIndex={0}>
        <div className="thread-in">
          {hasMore ? <Button className="older" onClick={() => { height.current = box.current!.scrollHeight; stick.current = false; void loadOlder() }}>{t('Load earlier messages')}</Button> : <Greeting at={c?.createdAt ?? Date.now()} />}
          {messages.map((m, i) => <Row key={m.id} m={m} last={i === messages.length - 1} />)}
        </div>
      </div>
      {away && <button type="button" className="to-end" aria-label={t('Scroll to the latest message')} onClick={() => { const b = box.current!; stick.current = true; b.scrollTo({ top: b.scrollHeight, behavior: document.documentElement.dataset.motion === 'off' ? 'auto' : 'smooth' }) }}><Icon name="chevronDown" size={18} stroke={2} /></button>}
    </>
  )
}

/** The well around the conversation: double rails, clipped corners and the raised centre tab. */
function Well({ w, h }: { w: number; h: number }) {
  const m = w / 2, c = 13
  if (!w) return null
  return (
    <svg className="well-frame" width={w} height={h} fill="none" aria-hidden="true">
      <defs><pattern id="gr" width="49" height="40" patternUnits="userSpaceOnUse"><path d="M49 0H0V40" stroke="#0b3a68" strokeOpacity=".2" strokeWidth="1" /><circle cx="0" cy="0" r="1" fill="#1b6fb0" fillOpacity=".4" /></pattern></defs>
      <path d={`M1 ${c}L${c} 1H${w - c}L${w - 1} ${c}V${h - c}L${w - c} ${h - 1}H${c}L1 ${h - c}Z`} fill="url(#gr)" />
      <path d={`M1 60V${c}L${c} 1H${m - 75}M${m + 140} 1H${w - c}L${w - 1} ${c}V${h - c}L${w - c} ${h - 1}H${c}L1 ${h - c}V60`} stroke="#1d5c96" strokeWidth="1.2" />
      <path d={`M1 70V${c}L${c} 1h42M${w - 56} 1h${43}L${w - 1} ${c}V70M${w - 1} ${h - 60}V${h - c}L${w - c} ${h - 1}h-30M1 ${h - 60}V${h - c}L${c} ${h - 1}h30M${m - 160} ${h - 1}h230`} stroke="#46a6e8" strokeWidth="1.5" />
      <path d={`M9 72V22l9-10h6M${w - 9} 72V22l-9-10h-12M9 ${h - 66}V${h - 28}l18 18h26M${w - 9} ${h - 66}V${h - 28}l-18 18h-26`} stroke="#174a7c" strokeWidth="1.1" />
    </svg>
  )
}
function HeadLine({ w }: { w: number }) {
  const m = w / 2 + 38
  if (!w) return null
  return (
    <svg className="head-line" width={w} height="16" fill="none" aria-hidden="true">
      <path d={`M1 12H${m - 103}l6-7H${m + 100}l7 6 5 1M${m + 102} 5l5 7H${w - 4}l3-4`} stroke="#1d68a6" strokeWidth="1.2" /><path d={`M1 12h30M${m - 98} 5H${m + 100}l7 7h12M${w - 46} 12h42l3-4`} stroke="#48aef0" strokeWidth="1.5" /><path d={`M${m - 185} 1h74l5-4`} stroke="#1a5088" strokeWidth="1.1" />
    </svg>
  )
}

function Line({ icon, tone, label, value, extra }: { icon: string; tone: string; label: string; value: string; extra?: ReactNode }) {
  return <li><span className={cx('ring', tone)}><Icon name={icon} size={24} stroke={1.9} /></span><span className="ln-tx"><small>{label}</small><b title={value}>{value}</b></span>{extra}</li>
}

export function Assistant() {
  const { ai, stats, go } = useApp()
  const [well, { w, h }] = useSize<HTMLDivElement>()
  const [head, { w: hw }] = useSize<HTMLElement>()
  const online = ai.state === 'online'
  const word = { online: t('ONLINE'), offline: t('OFFLINE'), unknown: t('STANDBY'), blocked: t('BLOCKED'), none: t('NO MODEL') }[ai.state]
  const mode = ai.state === 'none' ? t('NO MODEL SELECTED') : ai.local ? t('LOCAL INTELLIGENCE INTERFACE') : t('CLOUD INTELLIGENCE INTERFACE')
  const ctx = ai.local ? Math.min(ai.contextTokens ?? 0, ai.caps?.context ?? Infinity) : (ai.caps?.context ?? null)
  const day = (f: (d: Day) => number | null) => stats?.trend.map(f) ?? []
  const trend = (v: (number | null)[]) => {
    const n = v.filter((x): x is number => x != null)
    const lo = Math.min(...n), hi = Math.max(...n), pad = Math.max(1, hi - lo) * 0.6
    return <Spark values={n.length < 2 ? [0, 0] : n} color="#2f9fe8" dots height={34} fill={false} range={n.length < 2 ? [-1, 1] : [lo - pad, hi + pad]} />
  }
  const upt = stats?.uptimeTrend.filter((x) => x != null) ?? []
  return (
    <div className="ast">
      <section className="ast-main panel f-main" aria-labelledby="as-h">
        <header ref={head} className="screen-head">
          <span className="avatar"><Emblem size={42} variant="avatar" /></span>
          <div><h1 id="as-h">{t('NEXUS AI ASSISTANT')}</h1><p>{mode}</p></div>
          <span className={cx('pill big state-pill', !online && 'off')} role="status"><i className="dot" />{word}</span>
          <ModelPicker />
          <HeadLine w={hw} />
        </header>
        <div ref={well} className="chat-well"><Well w={w} h={h} /><Thread /></div>
        <Composer variant="assistant" />
      </section>
      <div className="ast-side">
        <Panel frame="main" className="core" title={t('AI CORE STATUS')} right={<svg width="34" height="10" viewBox="0 0 34 10" fill="none" stroke="#2a6ca8" aria-hidden="true"><path d="M1 8l5-5 4 1 3 4ZM18 8l5-6 3 4 3-4 4 6" /></svg>}>
          <div className="core-id"><Emblem size={62} variant="core" /><div><b>NEXUS AI CORE</b><span>{ai.state === 'none' ? t('NOT CONFIGURED') : ai.local ? t('LOCAL LLM INTERFACE') : `${ai.providerName?.toUpperCase()}`}</span></div><span className={cx('pill big', online ? 'ok' : 'off')}><i className="dot" />{word}</span></div>
          <ul className="well lines">
            <Line icon="brain" tone="indigo" label={t('MODEL')} value={ai.model ?? t('None')} extra={ai.state === 'none' && <button type="button" className="link" onClick={() => go('settings', 'local')}>{t('Set up')}</button>} />
            <Line icon="document" tone="teal" label={t('CONTEXT LENGTH')} value={ctx ? t('{n} tokens', { n: tokens(ctx) }) : t('Not published')} />
            <Line icon="chat" tone="lime" label={t('RESPONSES')} value={String(stats?.responses ?? 0)} />
            <Line icon="clock" tone="violet" label={t('UPTIME')} value={stats?.uptime != null ? `${+stats.uptime.toFixed(1)}%` : t('Not measured yet')} extra={upt.length > 1 && <div className="up-spark"><Spark values={stats!.uptimeTrend} color="#2f9fe8" dots height={34} fill={false} range={[Math.min(95, ...(upt as number[])), 100]} /></div>} />
          </ul>
        </Panel>
        <Panel frame="main" className="stats" title={t('CONVERSATION STATS')}>
          <ul className="well lines">
            <Line icon="chat" tone="flat" label={t('Total Conversations')} value={String(stats?.conversations ?? 0)} extra={trend(day((d) => d.conversations))} />
            <Line icon="chat" tone="flat" label={t('Messages Exchanged')} value={String(stats?.messages ?? 0)} extra={trend(day((d) => d.messages))} />
            <Line icon="bolt" tone="flat" label={t('Avg Response Time')} value={stats?.avgResponseMs != null ? `${(stats.avgResponseMs / 1000).toFixed(1)}s` : '—'} extra={trend(day((d) => d.avgMs))} />
            <Line icon="check" tone="ok" label={t('Success Rate')} value={stats?.successRate != null ? `${Math.round(stats.successRate)}%` : '—'} extra={trend(day((d) => d.success))} />
          </ul>
        </Panel>
        <QuickActions frame="main" />
      </div>
    </div>
  )
}
