import { useState } from 'react'
import { CARDS, resetCards, resolve, setCard } from '../lib/cards'
import { useFit } from '../lib/fit'
import { when } from '../lib/format'
import { t } from '../lib/i18n'
import { statusOf } from '../lib/status'
import type { Screen } from '../lib/types'
import { modelLabel } from '../lib/format'
import { useApp } from '../store/app'
import { Icon } from './Icon'
import { Button, cx, Dialog, Select, Switch } from './ui'

const SCREENS: [Screen, string][] = [['dashboard', 'Dashboard'], ['assistant', 'Assistant'], ['system', 'System'], ['activity', 'Activity']]

/** Every card of a screen with its explanation and a switch. Cards that come and go with the space have three choices. */
export function CardList({ screen }: { screen: Screen }) {
  const stored = useApp((s) => s.settings.cards), tall = useFit((s) => s.tall)
  return (
    <ul className="rows card-list">
      {Object.entries(CARDS).filter(([, c]) => c.screen === screen).map(([id, c]) => {
        const on = resolve(id, stored, tall) !== 'off'
        return (
          <li key={id} className={cx(!on && 'gone')}><Icon name={c.icon} size={19} /><span className="grow"><b>{t(c.title)}</b><small>{t(c.tip)}</small></span>
            {c.extra ? <Select value={stored?.[id] === 'on' || stored?.[id] === 'fold' ? 'on' : stored?.[id] === 'off' ? 'off' : 'auto'} label={t(c.title)} options={[['auto', t('When there is room')], ['on', t('Always')], ['off', t('Never')]]} onChange={(v) => setCard(id, v === 'auto' ? null : v as 'on' | 'off', true)} />
              : <Switch checked={on} label={t(c.title)} onChange={(v) => setCard(id, v ? 'on' : 'off', true)} />}
          </li>
        )
      })}
    </ul>
  )
}

export function CardsDialog({ screen, onClose }: { screen?: Screen; onClose: () => void }) {
  const [at, set] = useState<Screen>(screen ?? 'dashboard')
  return (
    <Dialog title={t('Choose cards')} onClose={onClose} footer={<><Button icon="refresh" onClick={() => resetCards(at)}>{t('Restore defaults')}</Button><Button tone="primary" data-autofocus="" onClick={onClose}>{t('Done')}</Button></>}>
      <div className="tabs" role="tablist" aria-label={t('Screens')}>{SCREENS.map(([id, l]) => <button key={id} type="button" role="tab" aria-selected={at === id} onClick={() => set(id)}>{t(l)}</button>)}</div>
      <p className="hint">{t('The other cards take the space of a hidden one. You can also hide a card with the three dots in its corner.')}</p>
      <CardList screen={at} />
    </Dialog>
  )
}

/** What "online" and "offline" mean here: the internet and the AI model, each with its own state. */
export function StatusDialog({ onClose }: { onClose: () => void }) {
  const { online, ai, checkAi, go, stats } = useApp()
  const [busy, set] = useState(false)
  const st = statusOf(online, ai)
  const row = (icon: string, title: string, ok: boolean, word: string, text: string) => <li><span className={cx('ring', ok ? 'ok' : 'orange')}><Icon name={icon} size={22} /></span><span className="grow"><b>{title}</b><small>{text}</small></span><span className={cx('pill', !ok && 'off')}><i className="dot" />{word}</span></li>
  return (
    <Dialog title={t('Connection')} onClose={onClose} footer={<>{ai.state === 'none' ? <Button onClick={() => { onClose(); go('settings', 'local') }}>{t('Set up a model')}</Button> : <Button onClick={() => { onClose(); go('settings', ai.local ? 'local' : 'providers') }}>{t('Open Settings')}</Button>}<Button tone="primary" icon="refresh" data-autofocus="" busy={busy} onClick={() => { set(true); void checkAi().finally(() => set(false)) }}>{t('Check again')}</Button></>}>
      <ul className="rows status-rows">
        {row('wifi', t('Internet'), online, online ? t('Connected') : t('Not connected'), online ? t('This computer has a network connection.') : t('Local models and everything on this computer still work.'))}
        {row('brain', ai.model ? modelLabel(ai.model) : t('AI model'), st.aiOk, st.ai, st.aiTip)}
      </ul>
      <p className="hint">{t('The word at the top right sums up both. It says “Online” only when the internet and the AI model are fine.')}{ai.providerName && stats?.uptime != null ? ` ${t('{name} answered {n}% of the requests of the last week.', { name: ai.providerName, n: Math.round(stats.uptime) })}` : ''}{ai.checkedAt ? ` ${t('Last contact: {when}.', { when: when(ai.checkedAt) })}` : ''}</p>
    </Dialog>
  )
}
