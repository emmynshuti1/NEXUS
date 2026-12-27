import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useCallback, useEffect, useState } from 'react'
import { placeBar, useBar, type Way } from './components/Board'
import { Composer } from './components/Composer'
import { Dialogs } from './components/Dialogs'
import { Guide, Tour } from './components/Guide'
import { Emblem, Icon } from './components/Icon'
import { Markdown } from './components/Markdown'
import { MeetingBanner } from './components/Meeting'
import { Header, Sidebar, usePeek } from './components/Shell'
import { lookAround, SetupBanner } from './components/Setup'
import { Splash } from './components/Splash'
import { TalkPanel, TalkView } from './components/Talk'
import { Tips } from './components/Tips'
import { cx, IconButton } from './components/ui'
import { COMMANDS, pasteClipboard } from './lib/commands'
import { t } from './lib/i18n'
import { resetLayout } from './lib/layout'
import { call, on } from './lib/ipc'
import { shortcutFrom, sameShortcut } from './lib/shortcuts'
import type { Message, Screen } from './lib/types'
import { speakable, toggleVoice, useVoice, useVoiceServices, useVoiceState } from './lib/voice'
import { Activity } from './screens/Activity'
import { Assistant } from './screens/Assistant'
import { Dashboard } from './screens/Dashboard'
import { Settings } from './screens/Settings'
import { System } from './screens/System'
import { botName, useApp } from './store/app'
import { tint } from './lib/theme'

const SCREENS: Record<Screen, () => React.ReactNode> = { dashboard: Dashboard, assistant: Assistant, system: System, activity: Activity, settings: Settings }

/** The design is drawn for 1678 x 937. Larger windows enlarge it, smaller ones shrink it a little and then reflow. */
export function autoZoom(w: number, h: number, user: number): number {
  return Math.round(Math.min(2.4, Math.max(0.84, Math.min(w / 1678, h / 937))) * user * 100) / 100
}

let zoom = 1
function useZoom() {
  const scale = useApp((s) => s.settings.uiScale)
  useEffect(() => {
    if (!scale) return
    let gone = false
    const fit = async () => {
      // devicePixelRatio contains the zoom, so the size of the window in its own units is known at any moment.
      const screen = await getCurrentWindow().scaleFactor().catch(() => 0) || devicePixelRatio / zoom
      if (gone) return
      const k = devicePixelRatio / screen, z = autoZoom(innerWidth * k, innerHeight * k, scale)
      if (Math.abs(z - zoom) < 0.015) return
      zoom = z
      void getCurrentWebview().setZoom(z).catch(() => {})
    }
    void fit()
    const h = () => void fit()
    window.addEventListener('resize', h)
    return () => { gone = true; window.removeEventListener('resize', h) }
  }, [scale])
  useEffect(() => {
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return
      e.preventDefault()
      if (Math.abs(e.deltaY) < 2) return
      const { zoom: to, settings } = useApp.getState()
      to(settings.uiScale + (e.deltaY < 0 ? 0.05 : -0.05))
    }
    window.addEventListener('wheel', wheel, { passive: false })
    return () => window.removeEventListener('wheel', wheel)
  }, [])
}
/** Shows the size for a moment after it changed. */
function ZoomHint() {
  const at = useApp((s) => s.zoomAt), scale = useApp((s) => s.settings.uiScale)
  const [on, set] = useState(false)
  useEffect(() => { if (!at) return; set(true); const h = setTimeout(() => set(false), 1600); return () => clearTimeout(h) }, [at])
  if (!on) return null
  return <div className="zoom-hint" role="status"><Icon name={scale >= 1 ? 'zoomIn' : 'zoomOut'} size={18} />{Math.round(scale * 100)}%{scale !== 1 && <button type="button" onClick={() => useApp.getState().zoom(1)}>{t('Reset')}</button>}</div>
}

const DIALOG_SAFE = ['settings', 'zoomIn', 'zoomOut', 'zoomReset', 'textLarger', 'textSmaller', 'textNormal', 'iconsLarger', 'iconsSmaller', 'fullscreen', 'theme', 'accent', 'highContrast', 'speakReplies', 'readLast', 'faster', 'slower', 'quit']
/** Runs what was asked for by a key pressed in another application, now or before this window existed. */
function useOutsideKeys() {
  useEffect(() => {
    const go = (id: string | null) => { if (id && COMMANDS[id]) setTimeout(() => COMMANDS[id].run(), 60) }
    void call<string | null>('pending_command').then(go).catch(() => {})
    return on<string>('run-command', go)
  }, [])
}
function useShortcuts() {
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      const { settings, modals, tour } = useApp.getState()
      // The number pad has its own plus and minus.
      const pad = e.ctrlKey && !e.altKey && !e.shiftKey ? { NumpadAdd: 'zoomIn', NumpadSubtract: 'zoomOut', Numpad0: 'zoomReset' }[e.code] : undefined
      const k = shortcutFrom(e)
      const id = pad ?? (k && Object.keys(settings.shortcuts ?? {}).find((x) => sameShortcut(settings.shortcuts[x], k)))
      if (!id || !COMMANDS[id] || (COMMANDS[id].global && !COMMANDS[id].inside)) return
      e.preventDefault()
      if (tour || document.querySelector('.guide,.splash,.talk') || (modals.length && !DIALOG_SAFE.includes(id))) return
      window.dispatchEvent(new CustomEvent('nexus-command', { detail: id }))
      COMMANDS[id].run()
    }
    window.addEventListener('keydown', h)
    // Browser menus and reload keys do not belong in a desktop application.
    const menu = (e: MouseEvent) => { if (!(e.target as HTMLElement).closest('input,textarea,.md,.me-tx')) e.preventDefault() }
    const keys = (e: KeyboardEvent) => { if (e.key === 'F5' || e.key === 'F3' || e.key === 'F7' || (e.ctrlKey && !e.altKey && ['r', 'p', 'j', 'u', 'g', 's', '+', '-', '=', '0'].includes(e.key.toLowerCase()))) e.preventDefault() }
    window.addEventListener('contextmenu', menu)
    window.addEventListener('keydown', keys)
    return () => { window.removeEventListener('keydown', h); window.removeEventListener('contextmenu', menu); window.removeEventListener('keydown', keys) }
  }, [])
}

/** Tells screen readers what arrived, and flashes the window for people who do not hear sounds. */
function Announcer() {
  const { settings } = useApp()
  const [text, set] = useState(''), [flash, setFlash] = useState(false)
  useEffect(() => {
    const reply = (e: Event) => { const m = (e as CustomEvent<Message>).detail; if (settings.announceReplies && m.status === 'ok') set(`${botName(settings)}: ${speakable(m.content).slice(0, 600)}`) }
    let h = 0
    const alert = () => { if (!settings.visualAlerts) return; setFlash(true); clearTimeout(h); h = window.setTimeout(() => setFlash(false), 900) }
    const off = on('reminder', alert)
    window.addEventListener('nexus-reply', reply)
    window.addEventListener('nexus-reply', alert)
    return () => { off(); clearTimeout(h); window.removeEventListener('nexus-reply', reply); window.removeEventListener('nexus-reply', alert) }
  }, [settings])
  return <><div className="sr" aria-live="polite">{text}</div>{flash && <div className="flash" aria-hidden="true" />}</>
}

/** The microphone is open somewhere outside this view: hands-free, or in one of the small windows. */
function MicBanner() {
  const { hands, mic } = useVoice(), save = useApp((s) => s.save)
  if (hands) return <div className="mic-banner" role="status"><Icon name="mic" size={15} />{t('The microphone is open. Say “Nexus” and your request.')}<button type="button" onClick={() => void save({ voiceActivation: false })}>{t('Turn off')}</button></div>
  if (!mic || mic.window === 'main' || mic.kind === 'wake') return null
  return <div className="mic-banner" role="status"><Icon name="mic" size={15} />{t('The microphone is open in the small window.')}<button type="button" onClick={() => void call('mic_close', { id: mic.id, finish: false }).catch(() => {})}>{t('Close the microphone')}</button></div>
}

/** Once for each start, also when the page is written anew in another language. */
let looked = false
function Main({ covered: splash }: { covered: boolean }) {
  const { screen, settings, go, rail, tour, set, save, version, open } = useApp()
  useZoom()
  useShortcuts()
  useVoiceServices()
  useOutsideKeys()
  const [guide, setGuide] = useState(!settings.firstRunDone)
  useEffect(() => {
    if (splash || guide || !settings.firstRunDone || looked) return
    looked = true
    const news = settings.seenVersion !== version
    if (news) {
      void save({ seenVersion: version })
      open({ kind: 'news' })
    }
    if (useApp.getState().ai.state === 'none') void lookAround(news)
  }, [splash]) // eslint-disable-line react-hooks/exhaustive-deps
  const finish = (to?: { tour?: boolean }) => {
    setGuide(false)
    void save({ firstRunDone: true, seenVersion: version })
    if (to?.tour) { go('dashboard'); set({ tour: true, settingsTab: 'general' }) }
  }
  useEffect(() => { const h = (e: Event) => { const what = (e as CustomEvent<string>).detail; if (what === 'reset') resetLayout(); else placeBar(what.replace('sidebar_', '') as Way) }; window.addEventListener('nexus-arrange', h); return () => window.removeEventListener('nexus-arrange', h) }, [])
  const View = SCREENS[screen], peek = usePeek(), bar = useBar()
  return (
    <>
      <div className={cx('app', `s-${screen}`, rail && 'rail', peek.on && 'peek', bar.className)} style={bar.style} inert={(guide || tour) || undefined}>
        <a className="skip" href="#main">{t('Skip to content')}</a>
        <Header />
        <Sidebar peek={peek} />
        <main id="main" key={screen} tabIndex={-1}><View /></main>
        <MicBanner />
        {!guide && <SetupBanner />}
        <MeetingBanner />
        <Dialogs />
        <ZoomHint />
      </div>
      <TalkView />
      <Announcer />
      <Tips />
      {guide && !splash && <Guide done={finish} />}
      {tour && !splash && <Tour done={() => { set({ tour: false }); if (!useApp.getState().ai.model && settings.firstRunDone && useApp.getState().settingsTab !== 'general') go('settings', useApp.getState().settingsTab); else if (useApp.getState().ai.state === 'none') useApp.getState().open({ kind: 'setup' }) }} />}
    </>
  )
}
/** Known before the settings are read, because the last start left a note. */
const showSplash = () => { try { return JSON.parse(localStorage.getItem('nexus-look') ?? '{}').splash !== false } catch { return true } }

function Quick() {
  const { messages, active, select, settings } = useApp()
  const last = messages.slice(-6), lead = useVoiceState((s) => s.lead)
  useVoiceServices()
  useOutsideKeys()
  useEffect(() => { const h = (e: KeyboardEvent) => { const k = shortcutFrom(e); if (k && sameShortcut(settings.shortcuts.voice, k)) { e.preventDefault(); toggleVoice() } }; window.addEventListener('keydown', h); return () => window.removeEventListener('keydown', h) }, [settings.shortcuts.voice])
  useEffect(() => on('quick-shown', () => document.getElementById('composer')?.focus()), [])
  useEffect(() => { const h = (e: KeyboardEvent) => e.key === 'Escape' && void call('window_action', { action: 'hide' }); window.addEventListener('keydown', h); return () => window.removeEventListener('keydown', h) }, [])
  useEffect(() => { const b = document.querySelector('.quick-log'); if (b) b.scrollTop = b.scrollHeight }, [messages])
  return (
    <div className="quick-win panel f-main">
      <header data-tauri-drag-region><Emblem size={30} /><b data-tauri-drag-region>{botName(settings).toUpperCase()}</b><span className="grow" data-tauri-drag-region /><button type="button" className="q-clip" onClick={() => void pasteClipboard()}><Icon name="copy" size={14} />{t('Copied text')}</button>{active != null && <IconButton icon="plus" size={16} label={t('New conversation')} onClick={() => void select(null)} />}<IconButton icon="close" size={14} label={t('Close')} onClick={() => void call('window_action', { action: 'hide' })} /></header>
      <div className="quick-log" role="log">{last.length ? last.map((m) => <div key={m.id} className={`q-${m.role}`}>{m.role === 'user' ? m.content : m.content && !(lead?.id === m.id && !lead.shown) ? <Markdown text={lead?.id === m.id ? m.content.slice(0, lead.shown) : m.content} /> : m.error ? <p className="err">{(JSON.parse(m.error) as { message: string }).message}</p> : <span className="typing"><i /><i /><i /></span>}</div>) : <p className="hint">{t('Ask anything. Press Escape to hide this window.')}</p>}</div>
      <Composer variant="quick" /><Dialogs /><Tips />
    </div>
  )
}

/** Gradients shared by every emblem. */
const Defs = () => <svg width="0" height="0" style={{ position: 'absolute' }} aria-hidden="true"><defs><radialGradient id="nx-emblem"><stop offset="0" stopColor={tint('#0668cf')} stopOpacity=".7" /><stop offset=".7" stopColor={tint('#033a80')} stopOpacity=".35" /><stop offset="1" stopColor={tint('#021a3c')} stopOpacity="0" /></radialGradient></defs></svg>

export function App({ view }: { view: 'main' | 'quick' | 'talk' }) {
  const quick = view !== 'main'
  const { ready, boot, tongue } = useApp()
  const [err, setErr] = useState('')
  // One opening screen from the first picture until everything is there.
  const [splash, setSplash] = useState(() => !quick && showSplash())
  const endSplash = useCallback(() => setSplash(false), [])
  // The window appears with the first picture. The opening screen covers the rest of the loading.
  useEffect(() => { requestAnimationFrame(() => void call('ready').catch(() => {})); void boot(quick).catch((e) => setErr(e.message)) }, [boot, quick])
  if (err) return <div className="fatal" role="alert"><Icon name="alert" size={40} /><h1>{t('NEXUS could not load its data')}</h1><p>{err}</p><button type="button" className="btn primary" onClick={() => location.reload()}>{t('Try again')}</button></div>
  return <><Defs />{ready ? (view === 'talk' ? <TalkPanel key={tongue} /> : quick ? <Quick key={tongue} /> : <Main key={tongue} covered={splash} />) : !splash && <div className="boot"><Emblem size={72} /></div>}{splash && <Splash done={endSplash} />}</>
}
