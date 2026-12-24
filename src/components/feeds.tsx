import type { ReactNode } from 'react'
import { stamp, time, when } from '../lib/format'
import { t } from '../lib/i18n'
import type { ActivityEvent } from '../lib/types'
import { useApp } from '../store/app'
import { hasIcon, Icon } from './Icon'
import { confirmClear } from './Composer'
import { useRows } from './Cards'
import { cx, Empty, Panel, Tile } from './ui'

/** Icon and colour of an event. The colour never carries meaning alone: the icon and the text repeat it. */
export function look(e: ActivityEvent): { icon: string; tone: string } {
  const icon = hasIcon(e.icon) ? e.icon : 'info'
  if (e.level === 'error') return { icon: 'alert', tone: 'red' }
  if (e.level === 'warning') return { icon, tone: 'orange' }
  if (e.icon === 'terminal') return { icon, tone: 'orange' }
  if (e.icon === 'battery') return { icon: 'batteryV', tone: 'green' }
  if (e.category === 'ai' || e.category === 'model') return { icon, tone: 'purple' }
  if (e.category === 'monitor' || e.icon === 'check') return { icon, tone: 'green' }
  if (e.title === 'New conversation started') return { icon, tone: 'teal' }
  return { icon, tone: 'blue' }
}

export function Feed({ upper }: { upper?: boolean }) {
  const { events, open } = useApp()
  const [ref, n] = useRows(52, 2, 14, 0, 43)
  return (
    <Panel card={upper ? 'feedL' : 'feed'} className={cx('feed', upper && 'upper')} frame={upper ? 'cyan' : 'dash'} title={upper ? t('LIVE ACTIVITY FEED') : t('ACTIVITY FEED')} right={<span className="live"><i className="dot" />{upper ? t('LIVE') : t('Live')}</span>}>
      <div ref={ref} className="feed-in">{events.length > 0 && <ul className="feed-list" style={{ '--n': n } as React.CSSProperties}>
        {events.slice(0, n).map((e) => {
          const { icon, tone } = look(e)
          return (
            <li key={e.id}>
              <button type="button" onClick={() => open({ kind: 'event', event: e })}>
                <span className={cx('ring', tone)}><Icon name={icon} size={24} stroke={1.8} /></span>
                <span className="feed-tx"><b>{t(e.title)}</b><small>{t(e.detail).replaceAll(' | ', '  |  ')}</small></span>
                <time>{time(e.ts)}</time>
              </button>
            </li>
          )
        })}
      </ul>}
      {!events.length && <Empty icon="pulse" title={t('No activity yet')} />}</div>
    </Panel>
  )
}

export function QuickActions({ frame }: { frame: 'main' | 'cyan' }) {
  const { select, go, open } = useApp()
  return (
    <Panel card={frame === 'main' ? 'actionsA' : 'actionsL'} title={t('QUICK ACTIONS')} frame={frame} className="actions">
      <div className="tiles two">
        <Tile icon="plus" label={t('New Conversation')} cmd="newConversation" tip={t('Starts an empty conversation. The current one is kept.')} onClick={() => { void select(null); go('assistant') }} />
        <Tile icon="trash" label={t('Clear Chat')} cmd="clearChat" tip={t('Deletes all messages of the open conversation, after asking you.')} onClick={confirmClear} />
        <Tile icon="cpu" label={t('System Info')} cmd="systemInfo" tip={t('Processor, memory, graphics, storage and Windows version.')} onClick={() => open({ kind: 'info' })} />
        <Tile icon="book" label={t('Help')} cmd="help" tip={t('Guide, tour, shortcuts and answers to common questions.')} onClick={() => open({ kind: 'help' })} />
      </div>
    </Panel>
  )
}

export function LogLines({ events, limit }: { events: ActivityEvent[]; limit: number }) {
  return (
    <ul className="logs">
      {events.slice(0, limit).map((e) => <li key={e.id} className={e.level}><i aria-hidden="true" /><time title={when(e.ts)}>{stamp(e.ts)}</time><span>{logText(e)}</span></li>)}
      {!events.length && <li className="none"><span>{t('Nothing logged yet.')}</span></li>}
    </ul>
  )
}
const logText = (e: ActivityEvent): ReactNode => (e.detail && e.source !== 'user' && e.detail.length < 60 && !e.detail.includes('|') ? `${t(e.title)}: ${t(e.detail)}` : t(e.title))
