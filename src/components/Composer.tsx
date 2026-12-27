import { useEffect, useRef, useState } from 'react'
import { bytes } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import { slash } from '../lib/commands'
import { startTalk, stopSpeaking, useVoice } from '../lib/voice'
import type { Attachment, Item } from '../lib/types'
import { addFiles, botName, onChanged, useApp } from '../store/app'
import { Icon } from './Icon'
import { loadCommands, pluginCommands } from './Plugins'
import { cx, IconButton, Switch } from './ui'
import { tint } from '../lib/theme'

export async function pickFiles() {
  const { toast, fail } = useApp.getState()
  try {
    const list = await call<Attachment[]>('attachments_pick')
    list.filter((a) => a.error).forEach((a) => toast(a.error!, 'error'))
    addFiles(list.filter((a) => !a.error))
  } catch (e) {
    fail(e)
  }
}

/** A picture of the screen without NEXUS on it, attached to the next message. */
export async function grabScreen() {
  const { fail, go, screen } = useApp.getState()
  try {
    const list = await call<Attachment[]>('screen_attach')
    addFiles(list.filter((a) => !a.error))
    if (screen !== 'assistant' && !document.querySelector('.quick-win')) go('assistant')
    setTimeout(() => document.getElementById('composer')?.focus(), 60)
  } catch (e) { fail(e) }
}

interface Choice { key: string; hint: string; icon: string; pick: () => void }
/** Commands and saved prompts while the message begins with a slash. */
function useSlash(draft: string): Choice[] {
  const [prompts, set] = useState<Item[]>([])
  const active = /^\/\S*$/.test(draft)
  useEffect(() => { if (!active) return; const load = () => void Promise.all([call<Item[]>('items_list', { kind: 'prompts' }), loadCommands()]).then(([l]) => set(l ?? [])).catch(() => {}); load(); return onChanged(['prompts', 'plugins'], load) }, [active])
  if (!active) return []
  const q = draft.toLowerCase(), put = (text: string) => useApp.getState().set({ draft: text })
  const own = prompts.map((p): Choice => ({ key: `/${p.title.toLowerCase().replace(/\s+/g, '-')}`, hint: p.body.slice(0, 70), icon: 'chat', pick: () => put(p.body) }))
  return [...slash().map((c): Choice => ({ key: c.key, hint: c.hint, icon: c.icon, pick: () => { if (c.insert) put(c.insert); else { put(''); c.run?.() } } })), ...pluginCommands().map((c): Choice => ({ key: c.key, hint: c.title, icon: 'layers', pick: () => put(c.prompt) })), ...own].filter((c) => c.key.startsWith(q)).slice(0, 9)
}

export function AttachmentList() {
  const { attachments, set, reading, open } = useApp()
  if (!attachments.length && !reading) return null
  return (
    <ul className="attached" aria-label={t('Attached files')}>
      {reading && <li className="reading" role="status"><span className="spinner" /><span>{t('Writing down the speech in {name}…', { name: reading })}</span></li>}
      {attachments.map((a, i) => (
        <li key={a.id}>
          <button type="button" className="file-look" title={t('Look into {name}', { name: a.name })} data-tip={t('Shows the file with its pages, tables or pictures. You can search it and ask about any part.')} onClick={() => open({ kind: 'preview', list: attachments.map((x) => ({ source: { id: x.id! }, name: x.name })), index: i })}>
          <Icon name={{ image: 'palette', table: 'grid', mail: 'send', archive: 'layers', recording: 'mic' }[a.kind] ?? 'document'} size={14} /><span>{a.name}</span><small>{bytes(a.size, 0)}{a.truncated ? ` · ${t('first part only')}` : ''}</small></button>
          <button type="button" aria-label={t('Remove {name}', { name: a.name })} onClick={() => { if (a.id != null) void call('attachment_drop', { id: a.id }); set({ attachments: attachments.filter((x) => x !== a) }) }}><Icon name="close" size={11} stroke={2.4} /></button>
        </li>
      ))}
    </ul>
  )
}

/** One input for the whole application. The three variants differ only in what surrounds the field. */
export function Composer({ variant }: { variant: 'dashboard' | 'assistant' | 'activity' | 'quick' }) {
  const { draft, set, send, busy, active, go, settings, attachments } = useApp()
  const [sending, setSending] = useState(false)
  const box = useRef<HTMLTextAreaElement>(null)
  const voice = useVoice()
  const running = active != null && busy.has(active)
  const choices = useSlash(draft)
  const [at, setAt] = useState(0), [shut, setShut] = useState('')
  const menu = choices.length > 0 && shut !== draft
  useEffect(() => setAt(0), [draft])
  const submit = async () => {
    if (running || sending || (!draft.trim() && !attachments.length)) return
    setSending(true)
    const ok = await send(draft)
    setSending(false)
    if (ok && (variant === 'dashboard' || variant === 'activity')) go('assistant')
  }
  useEffect(() => {
    const el = box.current
    if (!el) return
    el.style.height = 'auto'
    el.style.height = `${Math.min(el.scrollHeight, 150)}px`
    el.style.overflowY = el.scrollHeight > 150 ? 'auto' : 'hidden'
  }, [draft])
  useEffect(() => {
    if (variant === 'assistant' || variant === 'quick') box.current?.focus()
  }, [variant, active])
  const hold = settings.voiceMode === 'hold'
  const micProps = hold
    ? { onPointerDown: () => void voice.start(), onPointerUp: () => voice.stop(), onPointerLeave: () => (voice.state === 'listening' || voice.state === 'opening') && voice.stop(), onKeyDown: (e: React.KeyboardEvent) => e.key === ' ' && !e.repeat && void voice.start(), onKeyUp: (e: React.KeyboardEvent) => e.key === ' ' && voice.stop() }
    : { onClick: () => voice.toggle() }
  const micLabel = voice.state === 'opening' ? t('The microphone is being opened.') : voice.state === 'listening' ? t('Stop listening') : voice.state === 'working' ? t('Recognising speech') : hold ? t('Hold to talk') : t('Speak')
  const lead = variant === 'activity' ? <Icon name="chat" size={32} stroke={1.7} /> : variant === 'assistant' ? <Diamond /> : <Icon name="mic" size={26} />
  return (
    <div className={cx('composer', variant)}>
      {menu && <ul id="slash" className="slash" role="listbox" aria-label={t('Commands')}>{choices.map((c, n) => <li key={c.key + n} id={`sl-${n}`} role="option" aria-selected={n === at} className={cx(n === at && 'on')} onMouseMove={() => setAt(n)} onMouseDown={(e) => { e.preventDefault(); c.pick(); box.current?.focus() }}><Icon name={c.icon} size={17} /><b>{c.key}</b><span>{c.hint}</span></li>)}</ul>}
      <button type="button" className={cx('orb', voice.state, voice.voice && 'hears')} aria-label={micLabel} title={micLabel} data-cmd="voice" data-tip={hold ? t('Hold the button while you speak, and release it to send your words to the message field.') : t('Press once and speak. Your words appear in the message field after a short pause.')} aria-pressed={voice.state === 'listening'} style={{ '--level': voice.level } as React.CSSProperties} {...micProps}>
        {voice.state === 'working' || voice.state === 'opening' ? <span className="spinner" /> : voice.state === 'listening' ? <Icon name="mic" size={26} /> : lead}
      </button>
      <div className="field">
        <AttachmentList />
        <div className="field-row">
          <textarea id="composer" ref={box} rows={1} value={draft} spellCheck placeholder={voice.state === 'listening' ? (voice.voice ? t('I hear you…') : t('Listening...')) : t('Ask {name} anything...', { name: botName(settings) })} aria-label={t('Message to NEXUS')}
            onChange={(e) => set({ draft: e.target.value })}
            role={menu ? 'combobox' : undefined} aria-expanded={menu || undefined} aria-controls={menu ? 'slash' : undefined} aria-activedescendant={menu ? `sl-${at}` : undefined}
            onKeyDown={(e) => {
              if (menu) {
                if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); return setAt((at + (e.key === 'ArrowDown' ? 1 : -1) + choices.length) % choices.length) }
                if (e.key === 'Tab' || (e.key === 'Enter' && !e.shiftKey)) { e.preventDefault(); return choices[at]?.pick() }
                if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); return setShut(draft) }
              }
              if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void submit() }
            }} />
          {running
            ? <button type="button" className="send stop" aria-label={t('Stop generating')} title={t('Stop generating')} data-cmd="stopReply" data-tip={t('Ends the reply. What has been written stays.')} onClick={() => void call('chat_cancel', { conversation: active })}><Icon name="stop" size={22} /></button>
            : <button type="button" className="send" aria-label={t('Send')} title={t('Send')} data-tip={t('Enter sends, Shift and Enter start a new line. Type a slash for commands.')} disabled={sending || (!draft.trim() && !attachments.length)} onClick={() => void submit()}><Icon name="send" size={27} stroke={1.8} /></button>}
        </div>
      </div>
      {variant === 'dashboard' && (
        <div className="voice-box">
          <VoiceSwitch />
          <IconButton icon="gear" size={18} label={t('Voice settings')} cmd="voiceSettings" tip={t('Microphone, language, voice and speed.')} onClick={() => go('settings', 'voice')} />
          <IconButton icon="hexNut" size={18} label={t('Assistant settings')} cmd="providerSettings" tip={t('AI providers, keys, and how NEXUS answers.')} onClick={() => go('settings', 'providers')} />
        </div>
      )}
      {variant === 'assistant' && (
        <div className="keys-box">
          <div className="voice-box in"><VoiceSwitch /><IconButton icon="gear" size={18} label={t('Voice settings')} cmd="voiceSettings" tip={t('Microphone, language, voice and speed.')} onClick={() => go('settings', 'voice')} /></div>
          <div className="keys-row">
            <button type="button" className="key-act" title={t('New Conversation')} data-cmd="newConversation" data-tip={t('Starts an empty conversation. The current one is kept.')} onClick={() => void useApp.getState().select(null)}><Icon name="plus" size={15} />{t('New')}</button>
            <button type="button" className="key-act" title={t('Clear Chat')} data-cmd="clearChat" data-tip={t('Deletes all messages of the open conversation, after asking you.')} onClick={() => confirmClear()}><Icon name="trash" size={15} />{t('Clear')}</button>
            <IconButton icon="camera" size={19} label={t('Ask about my screen')} cmd="screenshot" tip={t('Takes a picture of the screen without NEXUS and attaches it to your question.')} onClick={() => void grabScreen()} />
            <IconButton icon="clip" size={19} label={t('Attach files')} cmd="attach" tip={t('Documents, tables, slides, books, emails, archives, code, pictures, scans and recordings. You can also drop files on the window.')} onClick={() => void pickFiles()} />
          </div>
        </div>
      )}
      {voice.missing && variant !== 'quick' && <button type="button" className="voice-hint" onClick={() => { voice.dismiss(); go('settings', 'voice') }}>{t('Set up speech recognition')}</button>}
      <span className="sr" role="status">{voice.state === 'listening' ? t('Listening') : voice.state === 'working' ? t('Recognising speech') : ''}</span>
      {variant === 'quick' && <><IconButton icon="camera" size={18} label={t('Ask about my screen')} onClick={() => void grabScreen()} /><IconButton icon="external" size={18} label={t('Open in NEXUS')} onClick={() => { void call('window_action', { action: 'main' }); void call('window_action', { action: 'hide' }) }} /></>}
    </div>
  )
}

export function confirmClear() {
  const { active, messages, open, select, fail, toast } = useApp.getState()
  if (active == null || !messages.length) return toast(t('There is nothing to clear.'))
  open({
    kind: 'confirm', title: t('Clear this chat?'), body: t('All messages in this conversation will be permanently deleted. The conversation itself stays.'), action: t('Clear'), danger: true,
    run: async () => { try { await call('conversation_clear', { id: active }); await select(active) } catch (e) { fail(e) } },
  })
}

/** Reading aloud on or off, and the way into a spoken conversation. The same on the dashboard and in the assistant. */
function VoiceSwitch() {
  const { settings, save } = useApp()
  return <><Icon name="speaker" size={18} /><span>{t('Voice')}</span><Switch checked={settings.speakReplies} onChange={(v) => { if (!v) stopSpeaking(); void save({ speakReplies: v }) }} label={t('Read replies aloud')} cmd="speakReplies" tip={t('NEXUS speaks its replies and writes them along with the voice.')} /><IconButton icon="wave" size={18} className="talk-btn" label={t('Talk with NEXUS')} cmd="conversationMode" tip={t('A spoken conversation: NEXUS listens, answers aloud and listens again.')} onClick={startTalk} /></>
}

const Diamond = () => (
  <svg width="38" height="38" viewBox="0 0 38 38" aria-hidden="true">
    <defs><linearGradient id="dm" x1="0" x2="1" y1="0" y2="1"><stop offset="0" stopColor={tint('#bff6ff')} /><stop offset="1" stopColor={tint('#1c8cf0')} /></linearGradient></defs>
    <path d="M19 4 31 19 19 34 7 19Z" fill="url(#dm)" /><path d="M19 12.500 24 19l-5 6.500L14 19Z" fill={tint('#0a5cc4')} /><circle cx="19" cy="19" r="2" fill={tint('#bff6ff')} />
  </svg>
)
