import { getCurrentWebview } from '@tauri-apps/api/webview'
import { useEffect, useState } from 'react'
import { confirmClear, Composer } from './components/Composer'
import { Dialogs } from './components/Dialogs'
import { Emblem, Icon } from './components/Icon'
import { Markdown } from './components/Markdown'
import { Header, Sidebar } from './components/Shell'
import { IconButton } from './components/ui'
import { t } from './lib/i18n'
import { call, on } from './lib/ipc'
import { shortcutFrom, sameShortcut } from './lib/shortcuts'
import type { Screen } from './lib/types'
import { toggleVoice, useVoice, useVoiceServices } from './lib/voice'
import { Activity } from './screens/Activity'
import { Assistant } from './screens/Assistant'
import { Dashboard } from './screens/Dashboard'
import { Settings } from './screens/Settings'
import { System } from './screens/System'
import { useApp } from './store/app'

const SCREENS: Record<Screen, () => React.ReactNode> = { dashboard: Dashboard, assistant: Assistant, system: System, activity: Activity, settings: Settings }

/** The design is drawn for 1678 x 937. Larger windows enlarge it, smaller ones shrink it a little and then reflow. */
export function autoZoom(w: number, h: number, user: number): number {
  return Math.round(Math.min(2.4, Math.max(0.84, Math.min(w / 1678, h / 937))) * user * 100) / 100
}

function useZoom() {
  const scale = useApp((s) => s.settings.uiScale)
  useEffect(() => {
    if (!scale) return
    let zoom = 1
    const fit = () => {
      const z = autoZoom(innerWidth * zoom, innerHeight * zoom, scale)
      if (Math.abs(z - zoom) < 0.015) return
      zoom = z
      void getCurrentWebview().setZoom(z).catch(() => {})
    }
    fit()
    window.addEventListener('resize', fit)
    return () => { window.removeEventListener('resize', fit); void getCurrentWebview().setZoom(1).catch(() => {}) }
  }, [scale])
}

function useShortcuts() {
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      const k = shortcutFrom(e)
      if (!k) return
      const { settings, go, select, open, modals } = useApp.getState()
      const id = Object.keys(settings.shortcuts ?? {}).find((x) => sameShortcut(settings.shortcuts[x], k))
      if (!id || id === 'quickAssistant' || (modals.length && id !== 'settings')) return
      e.preventDefault()
      const run: Record<string, () => void> = {
        newConversation: () => { void select(null); go('assistant') }, clearChat: confirmClear, search: () => open({ kind: 'palette' }), voice: toggleVoice,
        dashboard: () => go('dashboard'), assistant: () => go('assistant'), system: () => go('system'), activity: () => go('activity'), settings: () => go('settings'),
      }
      run[id]?.()
    }
    window.addEventListener('keydown', h)
    // Browser menus and reload keys do not belong in a desktop application.
    const menu = (e: MouseEvent) => { if (!(e.target as HTMLElement).closest('input,textarea,.md,.me-tx')) e.preventDefault() }
    const keys = (e: KeyboardEvent) => { if (e.key === 'F5' || (e.ctrlKey && ['r', 'p', 'j', 'u'].includes(e.key.toLowerCase())) || (e.ctrlKey && ['+', '-', '=', '0'].includes(e.key))) e.preventDefault() }
    window.addEventListener('contextmenu', menu)
    window.addEventListener('keydown', keys)
    return () => { window.removeEventListener('keydown', h); window.removeEventListener('contextmenu', menu); window.removeEventListener('keydown', keys) }
  }, [])
}

function MicBanner() {
  const { hands } = useVoice()
  const save = useApp((s) => s.save)
  if (!hands) return null
  return <div className="mic-banner" role="status"><Icon name="mic" size={15} />{t('The microphone is open. Say “Nexus” and your request.')}<button type="button" onClick={() => void save({ voiceActivation: false })}>{t('Turn off')}</button></div>
}

function Main() {
  const { screen, settings, go } = useApp()
  useZoom()
  useShortcuts()
  useVoiceServices()
  const [welcome, setWelcome] = useState(false)
  useEffect(() => { if (!settings.firstRunDone) setWelcome(true) }, []) // eslint-disable-line react-hooks/exhaustive-deps
  const View = SCREENS[screen]
  return (
    <div className={`app s-${screen}`}>
      <a className="skip" href="#main">{t('Skip to content')}</a>
      <Header />
      <Sidebar />
      <main id="main" key={screen} tabIndex={-1}><View /></main>
      <MicBanner />
      <Dialogs />
      {welcome && <Welcome done={(tab) => { setWelcome(false); void useApp.getState().save({ firstRunDone: true }); if (tab) go('settings', tab) }} />}
    </div>
  )
}

function Welcome({ done }: { done: (tab?: string) => void }) {
  return (
    <div className="welcome" role="dialog" aria-modal="true" aria-labelledby="wl">
      <div className="panel f-main">
        <Emblem size={84} /><h1 id="wl">{t('Welcome to NEXUS')}</h1>
        <p>{t('NEXUS can use an AI model on this computer, or an online provider you choose. Nothing is sent anywhere until you add an online provider.')}</p>
        <div className="wl-opts">
          <button type="button" autoFocus onClick={() => done('local')}><Icon name="cpu" size={30} /><b>{t('Use a local model')}</b><small>{t('Private and works offline. NEXUS looks for models you already have and suggests ones that fit this computer.')}</small></button>
          <button type="button" onClick={() => done('providers')}><Icon name="globe" size={30} /><b>{t('Connect an online provider')}</b><small>{t('OpenAI, Claude, Gemini or a compatible service, with your own API key.')}</small></button>
        </div>
        <button type="button" className="link" onClick={() => done()}>{t('Decide later')}</button>
      </div>
    </div>
  )
}

function Quick() {
  const { messages, active, select } = useApp()
  const last = messages.slice(-6)
  useVoiceServices()
  useEffect(() => on('quick-shown', () => document.getElementById('composer')?.focus()), [])
  useEffect(() => { const h = (e: KeyboardEvent) => e.key === 'Escape' && void call('window_action', { action: 'hide' }); window.addEventListener('keydown', h); return () => window.removeEventListener('keydown', h) }, [])
  useEffect(() => { const b = document.querySelector('.quick-log'); if (b) b.scrollTop = b.scrollHeight }, [messages])
  return (
    <div className="quick-win panel f-main">
      <header data-tauri-drag-region><Emblem size={30} /><b data-tauri-drag-region>NEXUS</b><span className="grow" data-tauri-drag-region />{active != null && <IconButton icon="plus" size={16} label={t('New conversation')} onClick={() => void select(null)} />}<IconButton icon="close" size={14} label={t('Close')} onClick={() => void call('window_action', { action: 'hide' })} /></header>
      <div className="quick-log" role="log">{last.length ? last.map((m) => <div key={m.id} className={`q-${m.role}`}>{m.role === 'user' ? m.content : m.content ? <Markdown text={m.content} /> : m.error ? <p className="err">{(JSON.parse(m.error) as { message: string }).message}</p> : <span className="typing"><i /><i /><i /></span>}</div>) : <p className="hint">{t('Ask anything. Press Escape to hide this window.')}</p>}</div>
      <Composer variant="quick" /><Dialogs />
    </div>
  )
}

/** Gradients shared by every emblem. */
const Defs = () => <svg width="0" height="0" style={{ position: 'absolute' }} aria-hidden="true"><defs><radialGradient id="nx-emblem"><stop offset="0" stopColor="#0668cf" stopOpacity=".7" /><stop offset=".7" stopColor="#033a80" stopOpacity=".35" /><stop offset="1" stopColor="#021a3c" stopOpacity="0" /></radialGradient></defs></svg>

export function App({ quick }: { quick: boolean }) {
  const { ready, boot } = useApp()
  const [err, setErr] = useState('')
  useEffect(() => { void boot(quick).catch((e) => setErr(e.message)).finally(() => requestAnimationFrame(() => void call('ready').catch(() => {}))) }, [boot, quick])
  if (err) return <div className="fatal" role="alert"><Icon name="alert" size={40} /><h1>{t('NEXUS could not load its data')}</h1><p>{err}</p><button type="button" className="btn primary" onClick={() => location.reload()}>{t('Try again')}</button></div>
  return <><Defs />{!ready ? <div className="boot"><Emblem size={72} /></div> : quick ? <Quick /> : <Main />}</>
}
