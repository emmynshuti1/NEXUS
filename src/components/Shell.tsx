import { getCurrentWindow } from '@tauri-apps/api/window'
import { useEffect, useMemo, useState } from 'react'
import { clock, longDate, when } from '../lib/format'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import type { Conversation, Screen } from '../lib/types'
import { useApp } from '../store/app'
import { newChat, setRail } from '../lib/commands'
import { Person } from './Avatar'
import { FocusPill } from './Extras'
import { Emblem, Icon } from './Icon'
import { cx, IconButton, MenuButton, useSize } from './ui'
import { tint } from '../lib/theme'

function Clock() {
  const [now, set] = useState(() => new Date())
  const visible = useApp((s) => s.visible)
  useApp((s) => s.settings.hour12)
  useEffect(() => {
    if (!visible) return
    let h: ReturnType<typeof setTimeout>
    // Aligned to the second, so the display never skips or lags.
    const tick = () => { const d = new Date(); set(d); h = setTimeout(tick, 1000 - d.getMilliseconds() + 5) }
    tick()
    return () => clearTimeout(h)
  }, [visible])
  return (
    <div className="clock">
      <div className="date">{longDate(now)}</div>
      <time dateTime={now.toISOString()} aria-label={`${t('Time')} ${clock(now, false)}`}>{clock(now)}</time>
    </div>
  )
}

/** The header rails: logo bracket, centre trapezoid and the long baseline, drawn to the real width. */
function HeaderFrame() {
  const [ref, { w }] = useSize<HTMLDivElement>()
  const m = w / 2, a = m - 135, b = m + 121
  return (
    <div ref={ref} className="head-frame" aria-hidden="true">
      {w > 0 && (
        <svg width={w} height="94" fill="none">
          <defs>
            <linearGradient id="hf" x1="0" x2="1"><stop offset="0" stopColor={tint('#123d6c')} /><stop offset=".5" stopColor={tint('#1f74b8')} /><stop offset="1" stopColor={tint('#123d6c')} /></linearGradient>
            <radialGradient id="hg"><stop offset="0" stopColor={tint('#1e90ff')} stopOpacity=".75" /><stop offset="1" stopColor={tint('#0a60d0')} stopOpacity="0" /></radialGradient>
          </defs>
          <path d={`M12 2H${w - 12}`} stroke={tint('#12345c')} strokeWidth="1.2" />
          <path d={`M0 86.500H295L303.500 78V${10}L297 4.500M286 9.500h9l5 5`} stroke={tint('#1f5f98')} strokeWidth="1.2" />
          <path d={`M282 86.500H295L303.500 78V66`} stroke={tint('#3f9bdc')} strokeWidth="1.5" />
          <path d={`M305 76V12L311 5.500`} stroke={tint('#1c5185')} strokeWidth="1.2" />
          <path d={`M311 76.500H${a - 17}l5-3 3.500-7M${a - 8} 76.500l3-6 4-4M${a - 8} 76.500H${b + 25}l-4-6-4-4M${b + 31} 66l4.500 7 6 3.500H${w - 17}`} stroke="url(#hf)" strokeWidth="1.2" />
          <path d={`M${a - 6} 6.500h8l3 1-3 9M${a + 5} 16l4.500-10.500H${b}l4 5 3 6`} stroke="url(#hf)" strokeWidth="1.3" />
          <path d={`M${b + 35} 76.500h17M${a - 30} 76.500h13`} stroke={tint('#4aa8ea')} strokeWidth="1.5" />
          <ellipse cx={m} cy="92" rx={Math.min(330, w * 0.2)} ry="17" fill="url(#hg)" className="head-glow" />
          <path d="M23 9.500h9M18 16V28M17 34v34M99 16l-4-5-6-1.500M99 66v11l-3 5h-7M18 72v7l5 4" stroke={tint('#1d5a92')} strokeWidth="1.1" />
        </svg>
      )}
    </div>
  )
}

export function WindowControls() {
  const [max, setMax] = useState(false)
  useEffect(() => {
    const read = () => void getCurrentWindow().isMaximized().then(setMax).catch(() => {})
    read()
    window.addEventListener('resize', read)
    return () => window.removeEventListener('resize', read)
  }, [])
  const act = (action: string) => void call('window_action', { action })
  return (
    <div className="win-controls">
      <button type="button" aria-label={t('Minimise')} title={t('Minimise')} onClick={() => act('minimize')}><Icon name="min" size={12} stroke={2} /></button>
      <button type="button" aria-label={max ? t('Restore') : t('Maximise')} title={max ? t('Restore') : t('Maximise')} onClick={() => act('maximize')}><Icon name={max ? 'restore' : 'max'} size={12} stroke={2} /></button>
      <button type="button" className="x" aria-label={t('Close')} title={t('Close')} onClick={() => act('close')}><Icon name="close" size={12} stroke={2} /></button>
    </div>
  )
}

export function Header() {
  const { go, open, online, unseen, settings, updateReady, updateAvailable, installed, avatar } = useApp()
  return (
    <header className="head" data-tauri-drag-region>
      <HeaderFrame />
      <div className="brand" data-tauri-drag-region>
        <Emblem size={64} />
        <div data-tauri-drag-region><div className="wordmark" data-tauri-drag-region>NEXUS</div><div className="tagline" data-tauri-drag-region>DIGITAL COMMAND CENTER</div></div>
      </div>
      <Clock />
      <div className="head-right">
        <FocusPill />
        {(updateReady || (updateAvailable && !installed)) && <button type="button" className="pill update-pill" title={updateReady ? t('Version {v} is ready to install', { v: updateReady }) : t('Version {v} is available.', { v: updateAvailable! })} onClick={() => open({ kind: 'updates' })}><Icon name="download" size={16} /><span>{t('Update')}</span></button>}
        <form role="search" className="search" onSubmit={(e) => { e.preventDefault(); open({ kind: 'palette' }) }}>
          <Icon name="search" size={21} />
          <input id="global-search" value="" onChange={(e) => open({ kind: 'palette', q: e.target.value })}
            onClick={() => open({ kind: 'palette' })} placeholder={t('Search...')} aria-label={t('Search conversations, tasks, notes, activity and commands')} autoComplete="off" />
        </form>
        <span className="head-ic">
          <IconButton icon="bell" size={24} label={unseen ? t('Notifications, {n} need attention', { n: unseen }) : t('Notifications')} onClick={() => go('activity')} />
          {unseen > 0 && <i className="badge" aria-hidden="true">{unseen > 9 ? '9+' : unseen}</i>}
        </span>
        <IconButton icon="gear" size={24} label={t('Settings')} className="head-ic" onClick={() => go('settings')} />
        <button type="button" className={cx('icon-btn head-ic head-me', avatar && 'pic')} aria-label={settings.userName ? t('Profile: {name}', { name: settings.userName }) : t('Profile')} title={settings.userName || t('Profile')} onClick={() => go('settings', 'general')}><Person size={32} icon={24} /></button>
        <div className={cx('pill head-pill', !online && 'off')} role="status" title={online ? t('This computer has a network connection') : t('No network connection. Local models still work.')}>
          <i className="dot" />{online ? t('Online') : t('Offline')}
        </div>
      </div>
      <WindowControls />
    </header>
  )
}

const NAV: [Screen, string, string][] = [['dashboard', 'home', 'Dashboard'], ['assistant', 'chat', 'Assistant'], ['system', 'monitor', 'System'], ['activity', 'list', 'Activity']]

export function useConversationMenu() {
  const { open, select, go, fail } = useApp()
  return (c: Conversation) => {
    const patch = (p: object) => call('conversation_update', { id: c.id, patch: p }).catch(fail)
    return [
      { label: t('Open'), icon: 'chat', run: () => { void select(c.id); go('assistant') } },
      { label: t('Rename'), icon: 'edit', run: () => open({ kind: 'prompt', title: t('Rename conversation'), label: t('Title'), value: c.title, action: t('Rename'), run: (v) => void patch({ title: v }) }) },
      { label: c.pinned ? t('Unpin') : t('Pin'), icon: 'pin', run: () => void patch({ pinned: !c.pinned }) },
      { label: t('Move to folder'), icon: 'folder', run: () => open({ kind: 'prompt', title: t('Move to folder'), label: t('Folder name (empty for none)'), value: c.folder, action: t('Move'), run: (v) => void patch({ folder: v }) }) },
      { label: t('Export as Markdown'), icon: 'upload', run: () => void call('conversation_export', { id: c.id }).catch(fail) },
      { label: t('Delete'), icon: 'trash', danger: true, run: () => open({ kind: 'confirm', title: t('Delete conversation?'), body: t('“{title}” and its {n} messages will be permanently deleted.', { title: c.title, n: c.messages }), action: t('Delete'), danger: true, run: () => call('conversation_delete', { id: c.id }).catch(fail) }) },
    ]
  }
}

export function Sidebar() {
  const { screen, go, conversations, active, select, version, busy, open, ai, online, rail } = useApp()
  const menu = useConversationMenu()
  const groups = useMemo(() => {
    const m = new Map<string, Conversation[]>()
    for (const c of conversations.slice(0, 200)) m.set(c.folder, [...(m.get(c.folder) ?? []), c])
    return [...m].sort(([a], [b]) => (a === '' ? -1 : b === '' ? 1 : a.localeCompare(b)))
  }, [conversations])
  const fresh = () => newChat()
  const ok = ai.state === 'online' || ai.state === 'unknown' || (ai.state === 'none' && online)
  return (
    <aside className="side panel f-dash" aria-label={t('Navigation')}>
      <nav aria-label={t('Main')}>
        {NAV.map(([id, icon, label]) => (
          <button key={id} type="button" className={cx('nav', screen === id && 'on')} aria-current={screen === id ? 'page' : undefined} onClick={() => go(id)} title={t(label)}>
            <Icon name={icon} size={28} stroke={1.5} /><span>{t(label)}</span>
          </button>
        ))}
      </nav>
      <div className="conv-head">
        <button type="button" className="conv-label" onClick={() => open({ kind: 'conversations' })} title={t('Search and organise conversations')}>{t('CONVERSATIONS')}</button>
        <IconButton icon="plusCircle" size={25} label={t('New conversation')} onClick={fresh} />
      </div>
      <button type="button" className="new-conv" onClick={fresh} title={t('New Conversation')}><Icon name="plus" size={22} stroke={1.5} /><span>{t('New Conversation')}</span></button>
      <div className="conv-list">
        {groups.map(([folder, list]) => (
          <div key={folder} role="group" aria-label={folder || t('Conversations')}>
            {folder && <div className="conv-folder"><Icon name="folder" size={12} />{folder}</div>}
            {list.map((c) => (
              <div key={c.id} className={cx('conv', c.id === active && 'on')}>
                <button type="button" className="conv-main" aria-current={c.id === active || undefined} title={c.title} onClick={() => { void select(c.id); if (screen !== 'assistant') go('assistant') }}>
                  <span className="conv-ic">{busy.has(c.id) ? <span className="spinner" /> : <Icon name={c.temporary ? 'incognito' : c.pinned ? 'pin' : 'chat'} size={20} />}</span>
                  <span className="conv-tx"><b>{c.title}</b><small>{when(c.updatedAt)}</small></span>
                </button>
                <MenuButton items={menu(c)} label={t('Options for {title}', { title: c.title })} className="icon-btn conv-more"><Icon name="more" size={16} stroke={2.6} /></MenuButton>
              </div>
            ))}
          </div>
        ))}
        {!conversations.length && <p className="conv-empty">{t('Your conversations will appear here.')}</p>}
      </div>
      <footer className="side-foot">
        <i className={cx('dot', !ok && 'warn')} aria-hidden="true" />{rail && <IconButton icon="chevronRight" size={13} label={t('Wide sidebar')} onClick={() => setRail(false)} />}
        <button type="button" onClick={() => go('settings', 'about')} title={t('About NEXUS')}>NEXUS v{version}</button>
        <span className="side-state">{ok ? t('ready') : ai.state === 'none' ? t('no AI') : ai.state === 'unknown' ? t('standby') : t(ai.state)}</span>
      </footer>
    </aside>
  )
}
