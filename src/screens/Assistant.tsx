import { Fragment, memo, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { Spark } from '../components/charts'
import { Board } from '../components/Board'
import { Composer } from '../components/Composer'
import { QuickActions } from '../components/feeds'
import { Emblem, Icon } from '../components/Icon'
import { Markdown } from '../components/Markdown'
import { ModelPicker } from '../components/ModelPicker'
import { SavedCard } from '../components/Cards'
import { CARDS, setCard, useCards, } from '../lib/cards'
import { useFit } from '../lib/fit'
import { heights, useArranged, type Layout } from '../lib/layout'
import { statusOf } from '../lib/status'
import { Button, cx, IconButton, MenuButton, Panel, useSize, type MenuItem } from '../components/ui'
import { bytes, modelLabel, time, tokens } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Conversation, Day, Message, ToolRecord } from '../lib/types'
import { branch, copyText, followUps, newChat, regenerate, saveAsNote, toggleSidebar } from '../lib/commands'
import { speak, stopSpeaking, useVoiceState } from '../lib/voice'
import { Person } from '../components/Avatar'
import { botName, nameOf, useApp } from '../store/app'
import { tint } from '../lib/theme'

const opened = Date.now()
const COLLAPSED = 285

function Tools({ list }: { list: ToolRecord[] }) {
  if (!list.length) return null
  const why = (code: string) => ({ auth: t('its key was not accepted'), billing: t('your key has no quota left for it'), model_not_found: t('it is no longer offered'), timeout: t('it took too long'), rate_limited: t('the limit of your key is reached for now'), unavailable: t('it is overloaded'), network: t('it could not be reached'), context_length: t('the conversation is too long for it'), denied: t('local-only mode is on'), runtime_missing: t('its program is not installed') })[code] ?? t('it did not accept the request')
  const icon = { running: '', waiting: 'shield', ok: 'check', error: 'alert', denied: 'stop' }
  const word = { running: t('Working'), waiting: t('Waiting for your approval'), ok: t('Done'), error: t('Failed'), denied: t('Declined') }
  return (
    <ul className="tools" aria-label={t('Actions')}>
      {list.map((x, i) => x.name === 'switch_model' ? <li key={i} className="switched" data-tip={t('{a} did not answer: {why}. You can turn this off in Settings, AI Providers.', { a: x.detail, why: why(x.id) })}><Icon name="refresh" size={14} stroke={2} /><b>{t('{b} answers for {a}', { a: modelLabel(x.detail), b: modelLabel(x.result) })}</b><span>{why(x.id)}</span></li> : <li key={i} className={x.status}>{x.status === 'running' ? <span className="spinner" /> : <Icon name={icon[x.status]} size={14} stroke={2} />}<b>{t(x.title)}</b><span title={x.result || x.detail}>{x.detail}</span><em>{word[x.status]}</em></li>)}
    </ul>
  )
}

function Bubble({ m, last }: { m: Message; last: boolean }) {
  const { fail, open, settings, busy } = useApp()
  const lead = useVoiceState((s) => (s.lead?.id === m.id ? s.lead : null))
  const text = lead ? m.content.slice(0, lead.shown) : m.content
  const me = botName(settings)
  const star = () => void call('message_star', { id: m.id, on: !m.starred }).then(() => useApp.setState((s) => ({ messages: s.messages.map((x) => (x.id === m.id ? { ...x, starred: !m.starred } : x)) }))).catch(fail)
  const inner = useRef<HTMLDivElement>(null)
  const [tall, setTall] = useState(false)
  // Replies from earlier sessions open folded. A reply that arrives while you read stays open.
  const [shut, setShut] = useState(m.createdAt < opened)
  const live = m.status === 'streaming' || !!lead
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
  const retry = () => regenerate(m)
  const items: MenuItem[] = [
    { label: t('Copy'), icon: 'copy', run: () => copyText(m.content) },
    { label: t('Read aloud'), icon: 'speaker', run: () => void speak(m.content) },
    { label: t('Stop reading'), icon: 'stop', run: stopSpeaking },
    { label: m.starred ? t('Remove from saved') : t('Save message'), icon: 'star', run: star },
    { label: t('Regenerate'), icon: 'refresh', run: () => (last ? retry() : open({ kind: 'confirm', title: t('Regenerate this reply?'), body: t('This reply and all later messages will be replaced. Use a branch to keep them.'), action: t('Regenerate'), run: retry })) },
    { label: t('Branch from here'), icon: 'branch', run: () => branch(m) },
    { label: t('Save as note'), icon: 'document', run: () => saveAsNote(m) },
    // Only opens the form. What the reply said is never sent along.
    { label: t('Report this reply'), icon: 'alert', run: () => void call('link_open', { url: `${useApp.getState().repo}/issues/new?${new URLSearchParams({ template: 'reply.yml', model: m.model ?? '' })}` }).catch(fail) },
  ]
  const folded = clip && shut && !live
  const secs = m.latencyMs ? `${(m.latencyMs / 1000).toFixed(1)}s` : ''
  return (
    <article className={cx('msg bot', m.status)} aria-label={t('{name} at {time}', { name: me, time: time(m.createdAt) })}>
      <span className="avatar"><Emblem size={42} variant="avatar" /></span>
      <div className="bubble">
        <header><b>{me}</b><time>{time(m.createdAt)}</time>{m.starred && <Icon name="star" size={13} fill className="starred" />}</header>
        {!live && <MenuButton items={items} label={t('Message actions')} className="msg-menu"><Icon name="more" size={16} stroke={2.6} /></MenuButton>}
        <Tools list={m.tools} />
        {m.reasoning && <details className="think"><summary>{live && !text ? t('Thinking...') : t('Reasoning')}</summary><p>{m.reasoning}</p></details>}
        <div ref={inner} className={cx('msg-body', folded && 'clip')} style={folded ? { maxHeight: COLLAPSED } : undefined}>
          {text ? <Markdown text={text} /> : live && (!m.tools.length || !!lead) && <span className="typing" role="status" aria-label={t('NEXUS is thinking')}><i /><i /><i />{lead && m.content && <small>{t('Preparing the voice…')}</small>}</span>}
        </div>
        {err && (
          <div className={cx('msg-err', err.code === 'nobody' && 'calm')} role="alert"><Icon name="alert" size={18} /><span>{err.message}</span>
            {err.code === 'auth' || err.code === 'runtime_missing' || err.code === 'denied' ? <Button onClick={() => useApp.getState().go('settings', err.code === 'runtime_missing' ? 'local' : err.code === 'denied' ? 'privacy' : 'providers')}>{t('Open Settings')}</Button> : <Button icon="refresh" onClick={retry}>{t('Try again')}</Button>}
          </div>
        )}
        <footer>
          <span className={cx('state', live ? 'streaming' : err?.code === 'nobody' ? 'cancelled' : m.status)}><i aria-hidden="true" />{lead && !lead.waiting ? t('SPEAKING') : live ? t('GENERATING') : m.status === 'error' ? (err?.code === 'nobody' ? t('NO ANSWER') : t('FAILED')) : m.status === 'cancelled' ? t('STOPPED') : t('GENERATED')}</span>
          {!live && <small title={[m.model, secs, m.tokensOut ? t('{n} tokens', { n: m.tokensOut }) : ''].filter(Boolean).join(' · ')}>• {time(m.createdAt)}</small>}
          {lead && <button type="button" className="more" title={t('Show all')} data-tip={t('Stops the voice and shows the whole reply at once.')} onClick={stopSpeaking}><Icon name="stop" size={11} />{t('Show all')}</button>}
          {tall && !live && <button type="button" className="more" aria-expanded={!shut} onClick={() => setShut(!shut)}>{shut ? t('Show More') : t('Show Less')}<Icon name="chevronDown" size={11} stroke={2} style={shut ? undefined : { transform: 'rotate(180deg)' }} /></button>}
        </footer>
        {last && !live && !err && m.content && m.provider !== 'nexus' && settings.suggestions && !busy.has(m.conversationId) && <div className="follow" role="group" aria-label={t('Ways to continue')}>{followUps(m).map((f) => <button key={f.label} type="button" onClick={() => (f.run ? f.run() : void useApp.getState().send(f.text!))}>{f.label}</button>)}</div>}
      </div>
    </article>
  )
}

function Mine({ m }: { m: Message }) {
  const { fail, settings } = useApp()
  const who = nameOf(settings)
  const [edit, setEdit] = useState<string | null>(null)
  useEffect(() => { const h = (e: Event) => { if ((e as CustomEvent<number>).detail === m.id) setEdit(m.content) }; window.addEventListener('nexus-edit', h); return () => window.removeEventListener('nexus-edit', h) }, [m])
  const items: MenuItem[] = [
    { label: t('Edit and resend'), icon: 'edit', run: () => setEdit(m.content) },
    { label: t('Copy'), icon: 'copy', run: () => copyText(m.content) },
  ]
  const sent = useRef(false), go = () => { if (!edit?.trim() || sent.current) return; sent.current = true; void call('chat_edit', { message: m.id, text: edit }).then(() => setEdit(null)).catch(fail).finally(() => { sent.current = false }) }
  return (
    <article className={cx('msg me', edit != null && 'editing')} aria-label={t('{name} at {time}', { name: who, time: time(m.createdAt) })}>
      <span className="me-ic"><Person size={34} icon={24} /></span>
      <div className="me-tx">
        <header><b>{who}</b><time>{time(m.createdAt)}</time></header>
        {edit != null ? (
          <div className="me-edit">
            <textarea autoFocus value={edit} rows={3} aria-label={t('Edit message')} onChange={(e) => setEdit(e.target.value)} onKeyDown={(e) => { if (e.key === 'Escape') setEdit(null); if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); go() } }} />
            <p>{t('Later messages will be replaced.')}</p>
            <Button onClick={() => setEdit(null)}>{t('Cancel')}</Button><Button tone="primary" onClick={go}>{t('Resend')}</Button>
          </div>
        ) : <p>{m.content}</p>}
        {m.attachments.length > 0 && <ul className="attached in">{m.attachments.map((a, i) => <li key={i}><button type="button" className="file-look" title={t('Look into {name}', { name: a.name })} onClick={() => useApp.getState().open({ kind: 'preview', list: m.attachments.map((x, n) => ({ source: { message: m.id, index: n }, name: x.name })), index: i })}>{a.image ? <img src={`data:${a.image.mime};base64,${a.image.data}`} alt={a.name} /> : <Icon name="document" size={14} />}<span>{a.name}</span><small>{bytes(a.size, 0)}</small></button></li>)}</ul>}
      </div>
      <MenuButton items={items} label={t('Message actions')} className="msg-menu round"><Icon name="more" size={16} stroke={2.6} /></MenuButton>
    </article>
  )
}
const Row = memo(({ m, last }: { m: Message; last: boolean }) => (m.role === 'user' ? <Mine m={m} /> : <Bubble m={m} last={last} />))

function Greeting({ at }: { at: number }) {
  const { ai, go, settings, folder } = useApp()
  const none = ai.state === 'none'
  return (
    <article className="msg bot hello">
      <span className="avatar"><Emblem size={42} variant="avatar" /></span>
      <div className="bubble">
        <header><b>{botName(settings)}</b><time>{time(at)}</time></header>
        <div className="msg-body"><div className="md">
          <p>{settings.userName ? t('Hello {name}! I\'m {bot}, your AI assistant. I\'m here to help you with questions, analysis, planning, coding, and more.', { name: settings.userName, bot: botName(settings) }) : t('Hello! I\'m {bot}, your AI assistant. I\'m here to help you with questions, analysis, planning, coding, and more.', { bot: botName(settings) })}</p>
          {folder && <p>{t('This conversation begins in the folder “{name}”.', { name: folder })}</p>}
          {none ? <p>{t('Set up an AI model to begin. Commands such as /help already work.')} <button type="button" className="link" onClick={() => go('settings', 'local')}>{t('Set up a model')}</button></p> : <p>{t('What would you like to work on today?')}</p>}
        </div></div>
        <footer><span className={cx('state', none ? 'cancelled' : 'ok')}><i aria-hidden="true" />{none ? t('NO MODEL') : t('READY')}</span></footer>
      </div>
    </article>
  )
}

/** Searches inside the open conversation and walks through the matching messages. */
function FindBar({ box }: { box: React.RefObject<HTMLDivElement | null> }) {
  const { find, set, messages } = useApp()
  const [at, setAt] = useState(0)
  const q = (find ?? '').trim().toLowerCase()
  const hits = q.length < 2 ? [] : messages.filter((m) => m.content.toLowerCase().includes(q)).map((m) => m.id)
  const n = hits.length ? Math.min(at, hits.length - 1) : 0
  const cur = hits[n]
  useEffect(() => {
    const el = box.current
    if (!el || find == null) return
    el.querySelectorAll('.found').forEach((x) => x.classList.remove('found'))
    const m = cur != null ? el.querySelector(`[data-id="${cur}"]`) : null
    m?.classList.add('found')
    m?.scrollIntoView({ block: 'center' })
    return () => m?.classList.remove('found')
  }, [cur, find, box])
  if (find == null) return null
  const go = (d: number) => hits.length && setAt((n + d + hits.length) % hits.length)
  return (
    <div className="find" role="search">
      <Icon name="search" size={16} /><input id="find" autoFocus value={find} placeholder={t('Find in this conversation')} aria-label={t('Find in this conversation')} onChange={(e) => { setAt(0); set({ find: e.target.value }) }} onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); set({ find: null }) } if (e.key === 'Enter') { e.preventDefault(); go(e.shiftKey ? -1 : 1) } }} />
      <small role="status">{q.length > 1 ? (hits.length ? `${n + 1} / ${hits.length}` : t('No match')) : ''}</small>
      <IconButton icon="chevronUp" size={14} label={t('Previous match')} disabled={!hits.length} onClick={() => go(-1)} /><IconButton icon="chevronDown" size={14} label={t('Next match')} disabled={!hits.length} onClick={() => go(1)} /><IconButton icon="close" size={13} label={t('Close')} onClick={() => set({ find: null })} />
    </div>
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
      <FindBar box={box} />
      <div ref={box} className="thread" onScroll={scroll} role="log" aria-label={t('Conversation')} tabIndex={0}>
        <div className="thread-in">
          {hasMore ? <Button className="older" onClick={() => { height.current = box.current!.scrollHeight; stick.current = false; void loadOlder() }}>{t('Load earlier messages')}</Button> : <Greeting at={c?.createdAt ?? Date.now()} />}
          {messages.map((m, i) => <div key={m.id} data-id={m.id} className={cx('row', m.role === 'user' ? 'row-me' : 'row-bot')}><Row m={m} last={i === messages.length - 1} /></div>)}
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
      <defs><pattern id="gr" width="49" height="40" patternUnits="userSpaceOnUse"><path d="M49 0H0V40" stroke={tint('#0b3a68')} strokeOpacity=".2" strokeWidth="1" /><circle cx="0" cy="0" r="1" fill={tint('#1b6fb0')} fillOpacity=".4" /></pattern></defs>
      <path d={`M1 ${c}L${c} 1H${w - c}L${w - 1} ${c}V${h - c}L${w - c} ${h - 1}H${c}L1 ${h - c}Z`} fill="url(#gr)" />
      <path d={`M1 60V${c}L${c} 1H${m - 75}M${m + 140} 1H${w - c}L${w - 1} ${c}V${h - c}L${w - c} ${h - 1}H${c}L1 ${h - c}V60`} stroke={tint('#1d5c96')} strokeWidth="1.2" />
      <path d={`M1 70V${c}L${c} 1h42M${w - 56} 1h${43}L${w - 1} ${c}V70M${w - 1} ${h - 60}V${h - c}L${w - c} ${h - 1}h-30M1 ${h - 60}V${h - c}L${c} ${h - 1}h30M${m - 160} ${h - 1}h230`} stroke={tint('#46a6e8')} strokeWidth="1.5" />
      <path d={`M9 72V22l9-10h6M${w - 9} 72V22l-9-10h-12M9 ${h - 66}V${h - 28}l18 18h26M${w - 9} ${h - 66}V${h - 28}l-18 18h-26`} stroke={tint('#174a7c')} strokeWidth="1.1" />
    </svg>
  )
}
/** `end` is where the title ends. The short accent under it is left out when longer text would run into it. */
function HeadLine({ w, end }: { w: number; end: number }) {
  const m = w / 2 + 38
  if (!w) return null
  return (
    <svg className="head-line" width={w} height="16" fill="none" aria-hidden="true">
      <path d={`M1 12H${m - 103}l6-7H${m + 100}l7 6 5 1M${m + 102} 5l5 7H${w - 4}l3-4`} stroke={tint('#1d68a6')} strokeWidth="1.2" /><path d={`M1 12h30M${m - 98} 5H${m + 100}l7 7h12M${w - 46} 12h42l3-4`} stroke={tint('#48aef0')} strokeWidth="1.5" />{end < m - 195 && <path d={`M${m - 185} 1h74l5-4`} stroke={tint('#1a5088')} strokeWidth="1.1" />}
    </svg>
  )
}

function Line({ icon, tone, label, value, extra, tip }: { icon: string; tone: string; label: string; value: string; extra?: ReactNode; tip: string }) {
  return <li title={label} data-tip={`${value}. ${tip}`}><span className={cx('ring', tone)}><Icon name={icon} size={24} stroke={1.9} /></span><span className="ln-tx"><small>{label}</small><b>{value}</b></span>{extra}</li>
}

/** Heights of the cards in a side column. A folded card keeps the height of its title, the others share the rest. */
export const sideRows = (cards: string[], get: (id: string) => string, fr: Record<string, number>, sizes: Layout['sizes'], grow: number) => {
  const open = cards.filter((x) => get(x) !== 'fold'), own = open.some((x) => sizes?.[x]?.h), h = heights(open.map((x) => [x]), open.map((x) => ({ least: own ? 118 * grow : 0, share: fr[x] })), sizes).split(/ (?=minmax)/)
  return cards.map((x) => (get(x) === 'fold' ? 'auto' : h[open.indexOf(x)])).join(' ')
}

export function Assistant() {
  const { ai, stats, go, open, online: net, active, conversations, secret, settings, rail } = useApp()
  const get = useCards(), side = get('assistantSide') !== 'off'
  const { rows: placed, flip, sizes, side: wide } = useArranged('assistant'), grow = useFit((f) => f.grow), cards = placed.flat()
  const conv: Conversation | undefined = conversations.find((c) => c.id === active)
  const hidden = conv?.temporary || (active == null && secret)
  const [well, { w, h }] = useSize<HTMLDivElement>()
  const [head, { w: hw }] = useSize<HTMLElement>()
  const [title, { w: tw }] = useSize<HTMLDivElement>()
  const st = statusOf(net, ai)
  const mode = ai.state === 'none' ? t('NO MODEL SELECTED') : ai.local ? t('LOCAL INTELLIGENCE INTERFACE') : t('CLOUD INTELLIGENCE INTERFACE')
  const ctx = ai.local ? Math.min(ai.contextTokens ?? 0, ai.caps?.context ?? Infinity) : (ai.caps?.context ?? null)
  const day = (f: (d: Day) => number | null) => stats?.trend.map(f) ?? []
  const trend = (v: (number | null)[]) => {
    const n = v.filter((x): x is number => x != null)
    const lo = Math.min(...n), hi = Math.max(...n), pad = Math.max(1, hi - lo) * 0.6
    return <Spark values={n.length < 2 ? [0, 0] : n} color="#2f9fe8" dots height={34} fill={false} range={n.length < 2 ? [-1, 1] : [lo - pad, hi + pad]} />
  }
  const upt = stats?.uptimeTrend.filter((x) => x != null) ?? []
  const show = (id: string): ReactNode => (({
    core: () => <Panel frame="main" card="core" className="core" title={t('AI CORE STATUS')} right={<svg width="34" height="10" viewBox="0 0 34 10" fill="none" stroke={tint('#2a6ca8')} aria-hidden="true"><path d="M1 8l5-5 4 1 3 4ZM18 8l5-6 3 4 3-4 4 6" /></svg>}>
          <div className="core-id"><Emblem size={62} variant="core" /><div><b>NEXUS AI CORE</b><span>{ai.state === 'none' ? t('NOT CONFIGURED') : ai.local ? t('LOCAL LLM INTERFACE') : `${ai.providerName?.toUpperCase()}`}</span></div><span className={cx('pill big', st.aiOk ? 'ok' : 'off')}><i className="dot" />{st.ai}</span></div>
          <ul className="well lines">
            <Line icon="brain" tone="indigo" label={t('MODEL')} tip={t('The model that answers your messages. Change it with the button beside the state.')} value={ai.model ?? t('None')} extra={ai.state === 'none' && <button type="button" className="link" onClick={() => go('settings', 'local')}>{t('Set up')}</button>} />
            <Line icon="document" tone="teal" label={t('CONTEXT LENGTH')} tip={t('How much text the model can hold at once. A token is about three quarters of a word. Older messages are left out when a conversation grows beyond it.')} value={ctx ? t('{n} tokens', { n: tokens(ctx) }) : t('Not published')} />
            <Line icon="chat" tone="lime" label={t('RESPONSES')} tip={t('Replies you have received in all conversations.')} value={String(stats?.responses ?? 0)} />
            <Line icon="clock" tone="violet" label={t('UPTIME')} tip={t('How often this provider answered in the last seven days. Your own internet problems count as well.')} value={stats?.uptime != null ? `${+stats.uptime.toFixed(1)}%` : t('Not measured yet')} extra={upt.length > 1 && <div className="up-spark"><Spark values={stats!.uptimeTrend} color="#2f9fe8" dots height={34} fill={false} range={[Math.min(95, ...(upt as number[])), 100]} /></div>} />
          </ul>
        </Panel>,
    stats: () => <Panel frame="main" card="stats" className="stats" title={t('CONVERSATION STATS')}>
          <ul className="well lines">
            <Line icon="chat" tone="flat" label={t('Total Conversations')} tip={t('Conversations stored on this computer.')} value={String(stats?.conversations ?? 0)} extra={trend(day((d) => d.conversations))} />
            <Line icon="chat" tone="flat" label={t('Messages Exchanged')} tip={t('Your messages and the replies together.')} value={String(stats?.messages ?? 0)} extra={trend(day((d) => d.messages))} />
            <Line icon="bolt" tone="flat" label={t('Avg Response Time')} tip={t('Time from sending to the complete reply. Local models on a slow computer raise it. Waiting for your permission is not counted.')} value={stats?.avgResponseMs != null ? `${(stats.avgResponseMs / 1000).toFixed(1)}s` : '—'} extra={trend(day((d) => d.avgMs))} />
            <Line icon="check" tone="ok" label={t('Success Rate')} tip={t('Share of requests that ended with a reply.')} value={stats?.successRate != null ? `${Math.round(stats.successRate)}%` : '—'} extra={trend(day((d) => d.success))} />
          </ul>
        </Panel>,
    actionsA: () => <QuickActions frame="main" />, saved: () => <SavedCard />,
  }) as Record<string, () => ReactNode>)[id]?.()
  return (
    <Board screen="assistant" className={cx('ast', (!side || !cards.length) && 'alone', flip && 'flipped', !!wide && 'sized')} style={wide ? ({ '--side': `${wide * 100}%` } as React.CSSProperties) : undefined} show={show}>
      <section className="ast-main panel f-main" aria-labelledby="as-h">
        <header ref={head} className="screen-head">
          <span className="avatar"><Emblem size={42} variant="avatar" /></span>
          <div ref={title}><h1 id="as-h">{t('{name} AI ASSISTANT', { name: botName(settings).toUpperCase() })}</h1><p>{hidden ? <><Icon name="incognito" size={14} /> {t('PRIVATE, DELETED ON CLOSING')}</> : mode}</p></div>
          <IconButton icon="incognito" size={20} className={cx('head-tool', hidden && 'on')} label={t('New private conversation')} cmd="privateChat" tip={t('A conversation that is not kept. It is deleted when NEXUS closes.')} onClick={() => newChat(true)} /><IconButton icon="sidebar" size={19} className="head-tool" label={t('Narrow or wide sidebar')} cmd="sidebar" tip={t('Shrinks the list of screens and conversations on the left to icons, or opens it again.')} aria-pressed={rail} onClick={toggleSidebar} />
          <IconButton icon="sidebar" size={19} className={cx('head-tool side-tool', !side && 'on')} label={side ? t('Hide the right column') : t('Show the right column')} cmd="sideColumn" tip={t(CARDS.assistantSide.tip)} aria-pressed={!side} onClick={() => setCard('assistantSide', side ? 'off' : 'on', true)} />
          <button type="button" className={cx('pill big state-pill', !st.aiOk && 'off')} title={t('State of the AI model')} data-tip={st.aiTip} onClick={() => open({ kind: 'status' })}><i className="dot" />{st.ai}</button>
          <ModelPicker />
          <HeadLine w={hw} end={tw + 84} />
        </header>
        <div ref={well} className="chat-well"><Well w={w} h={h} /><Thread /></div>
        <Composer variant="assistant" />
      </section>
      {side && cards.length > 0 && <div className="ast-side" style={{ '--rows': sideRows(cards, get, { core: 347, stats: 242, actionsA: 185, saved: 200 }, sizes, grow) } as React.CSSProperties}>{cards.map((id) => <Fragment key={id}>{show(id)}</Fragment>)}</div>}
    </Board>
  )
}
