import { useEffect, useRef, useState } from 'react'
import { bytes } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import { useVoice } from '../lib/voice'
import type { Attachment } from '../lib/types'
import { useApp } from '../store/app'
import { Emblem, Icon } from './Icon'
import { cx, IconButton, Switch } from './ui'

export async function pickFiles() {
  const { set, toast, fail } = useApp.getState()
  try {
    const list = await call<Attachment[]>('attachments_pick')
    list.filter((a) => a.error).forEach((a) => toast(a.error!, 'error'))
    set({ attachments: [...useApp.getState().attachments, ...list.filter((a) => !a.error)].slice(0, 10) })
  } catch (e) {
    fail(e)
  }
}

export function AttachmentList() {
  const { attachments, set } = useApp()
  if (!attachments.length) return null
  return (
    <ul className="attached" aria-label={t('Attached files')}>
      {attachments.map((a) => (
        <li key={a.id}>
          <Icon name={a.kind === 'image' ? 'palette' : 'document'} size={14} /><span>{a.name}</span><small>{bytes(a.size, 0)}{a.truncated ? ` · ${t('first part only')}` : ''}</small>
          <button type="button" aria-label={t('Remove {name}', { name: a.name })} onClick={() => { if (a.id != null) void call('attachment_drop', { id: a.id }); set({ attachments: attachments.filter((x) => x !== a) }) }}><Icon name="close" size={11} stroke={2.4} /></button>
        </li>
      ))}
    </ul>
  )
}

/** One input for the whole application. The three variants differ only in what surrounds the field. */
export function Composer({ variant }: { variant: 'dashboard' | 'assistant' | 'activity' | 'quick' }) {
  const { draft, set, send, busy, active, go, settings, save, attachments, open } = useApp()
  const [sending, setSending] = useState(false)
  const box = useRef<HTMLTextAreaElement>(null)
  const voice = useVoice()
  const running = active != null && busy.has(active)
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
    ? { onPointerDown: () => void voice.start(), onPointerUp: () => voice.stop(), onPointerLeave: () => voice.state === 'listening' && voice.stop(), onKeyDown: (e: React.KeyboardEvent) => e.key === ' ' && !e.repeat && void voice.start(), onKeyUp: (e: React.KeyboardEvent) => e.key === ' ' && voice.stop() }
    : { onClick: () => voice.toggle() }
  const micLabel = voice.state === 'listening' ? t('Stop listening') : voice.state === 'working' ? t('Recognising speech') : hold ? t('Hold to talk') : t('Speak')
  const lead = variant === 'activity' ? <Icon name="chat" size={32} stroke={1.7} /> : variant === 'assistant' ? <Diamond /> : <Icon name="mic" size={26} />
  return (
    <div className={cx('composer', variant)}>
      <button type="button" className={cx('orb', voice.state)} aria-label={micLabel} title={micLabel} aria-pressed={voice.state === 'listening'} style={{ '--level': voice.level } as React.CSSProperties} {...micProps}>
        {voice.state === 'working' ? <span className="spinner" /> : voice.state === 'listening' ? <Icon name="mic" size={26} /> : lead}
      </button>
      <div className="field">
        <AttachmentList />
        <div className="field-row">
          <textarea id="composer" ref={box} rows={1} value={draft} spellCheck placeholder={voice.state === 'listening' ? t('Listening...') : t('Ask NEXUS anything...')} aria-label={t('Message to NEXUS')}
            onChange={(e) => set({ draft: e.target.value })}
            onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void submit() } }} />
          {running
            ? <button type="button" className="send stop" aria-label={t('Stop generating')} title={t('Stop generating')} onClick={() => void call('chat_cancel', { conversation: active })}><Icon name="stop" size={22} /></button>
            : <button type="button" className="send" aria-label={t('Send')} title={t('Send')} disabled={sending || (!draft.trim() && !attachments.length)} onClick={() => void submit()}><Icon name="send" size={27} stroke={1.8} /></button>}
        </div>
      </div>
      {variant === 'dashboard' && (
        <div className="voice-box">
          <Icon name="wave" size={19} /><span>{t('Voice')}</span>
          <Switch checked={settings.speakReplies} onChange={(v) => void save({ speakReplies: v })} label={t('Read replies aloud')} />
          <IconButton icon="gear" size={18} label={t('Voice settings')} onClick={() => go('settings', 'voice')} />
          <IconButton icon="hexNut" size={18} label={t('Assistant settings')} onClick={() => go('settings', 'providers')} />
        </div>
      )}
      {variant === 'assistant' && (
        <div className="keys-box">
          <button type="button" onClick={() => void useApp.getState().select(null)}><b>{settings.shortcuts.newConversation}</b><small>{t('New Conv')}</small></button>
          <button type="button" onClick={() => confirmClear()}><b>{settings.shortcuts.clearChat}</b><small>{t('Clear')}</small></button>
          <IconButton icon="clip" size={24} label={t('Attach files')} onClick={() => void pickFiles()} />
        </div>
      )}
      {voice.missing && variant !== 'quick' && <button type="button" className="voice-hint" onClick={() => { voice.dismiss(); go('settings', 'voice') }}>{t('Set up speech recognition')}</button>}
      <span className="sr" role="status">{voice.state === 'listening' ? t('Listening') : voice.state === 'working' ? t('Recognising speech') : ''}</span>
      {variant === 'quick' && <IconButton icon="external" size={18} label={t('Open in NEXUS')} onClick={() => { void call('window_action', { action: 'main' }); void call('window_action', { action: 'hide' }); open }} />}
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

const Diamond = () => (
  <svg width="38" height="38" viewBox="0 0 38 38" aria-hidden="true">
    <defs><linearGradient id="dm" x1="0" x2="1" y1="0" y2="1"><stop offset="0" stopColor="#bff6ff" /><stop offset="1" stopColor="#1c8cf0" /></linearGradient></defs>
    <path d="M19 4 31 19 19 34 7 19Z" fill="url(#dm)" /><path d="M19 12.500 24 19l-5 6.500L14 19Z" fill="#0a5cc4" /><circle cx="19" cy="19" r="2" fill="#bff6ff" />
  </svg>
)
export { Emblem }
