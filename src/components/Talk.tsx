import { useEffect } from 'react'
import { t } from '../lib/i18n'
import { interruptTalk, stopTalk, useVoiceState } from '../lib/voice'
import { botName, useApp } from '../store/app'
import { Icon } from './Icon'
import { Markdown } from './Markdown'
import { cx } from './ui'

/** A spoken conversation over the whole window: NEXUS listens, answers aloud and listens again. */
export function TalkView() {
  const { talk, level, heard, lead } = useVoiceState()
  const { messages, settings } = useApp()
  const on = talk !== 'off'
  useEffect(() => {
    if (!on) return
    const h = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); stopTalk() }
      if (e.key === ' ' && !(e.target as HTMLElement).closest('button')) { e.preventDefault(); interruptTalk() }
    }
    window.addEventListener('keydown', h, true)
    document.getElementById('talk-orb')?.focus()
    return () => window.removeEventListener('keydown', h, true)
  }, [on])
  if (!on) return null
  const last = messages.at(-1), text = last && lead?.id === last.id ? last.content.slice(0, lead.shown) : last?.content
  const word = { listening: t('Listening'), thinking: t('Thinking'), speaking: t('Speaking'), off: '' }[talk]
  const tip = { listening: t('Speak now. A short pause sends it.'), thinking: t('One moment.'), speaking: t('Press the circle to interrupt.'), off: '' }[talk]
  return (
    <div className={cx('talk', talk)} role="dialog" aria-modal="true" aria-label={t('Talk with NEXUS')}>
      <button id="talk-orb" type="button" className="talk-orb" style={{ '--level': level } as React.CSSProperties} aria-label={talk === 'speaking' ? t('Interrupt') : talk === 'listening' ? t('Send now') : word} onClick={interruptTalk}>
        <i /><i /><i /><Icon name={talk === 'speaking' ? 'speaker' : talk === 'thinking' ? 'brain' : 'mic'} size={46} stroke={1.4} />
      </button>
      <h2 role="status">{word}</h2><p className="talk-tip">{tip}</p>
      <div className="talk-log">
        {heard && talk !== 'listening' && <p className="talk-me">{heard}</p>}
        {last?.role === 'assistant' && text && talk !== 'listening' && <div className="talk-it"><b>{botName(settings)}</b><Markdown text={text} /></div>}
      </div>
      <button type="button" className="btn" onClick={stopTalk}><Icon name="close" size={14} />{t('End conversation')}<kbd>Esc</kbd></button>
    </div>
  )
}
