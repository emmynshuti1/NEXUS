import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { t } from '../lib/i18n'
import { ACCENTS, BASE } from '../lib/theme'
import { useApp } from '../store/app'
import { ProfileEditor } from './Avatar'
import { Emblem, Icon } from './Icon'
import { Button, cx, Dialog, Select, Switch } from './ui'

/** Themes and accents as small pictures of themselves. */
export function LookPicker() {
  const { settings, save } = useApp()
  const themes: [string, string][] = [['dark', t('Dark')], ['midnight', t('Midnight')], ['light', t('Light')], ['system', t('Like Windows')]]
  const names: Record<string, string> = { blue: t('Blue'), teal: t('Teal'), green: t('Green'), violet: t('Violet'), magenta: t('Pink'), amber: t('Amber') }
  return (
    <div className="looks">
      <div role="radiogroup" aria-label={t('Theme')} className="look-themes">{themes.map(([id, l]) => <button key={id} type="button" role="radio" aria-checked={settings.theme === id} className={cx('look', id)} onClick={() => void save({ theme: id as typeof settings.theme })}><span aria-hidden="true"><i /><i /><i /></span>{l}</button>)}</div>
      <div role="radiogroup" aria-label={t('Accent colour')} className="look-accents">{Object.keys(ACCENTS).map((id) => <button key={id} type="button" role="radio" aria-checked={settings.accent === id} aria-label={names[id]} title={names[id]} style={{ '--h': BASE + ACCENTS[id].hue } as React.CSSProperties} onClick={() => void save({ accent: id })} />)}
        <label className={cx('look-custom', settings.accent === 'custom' && 'on')}><span>{t('Own colour')}</span><input type="range" min={0} max={359} value={settings.accent === 'custom' ? settings.accentHue : BASE} aria-label={t('Own accent colour')} onChange={(e) => void save({ accent: 'custom', accentHue: +e.target.value })} /></label></div>
    </div>
  )
}

/** Shown once to new users. Every step can be skipped, and everything in it is also found in the settings. */
export function Guide({ done }: { done: (go?: { tab?: string; tour?: boolean }) => void }) {
  const { settings, save } = useApp()
  const [i, setI] = useState(0)
  const [ai, setAi] = useState<'local' | 'providers' | ''>('')
  const box = useRef<HTMLDivElement>(null)
  const last = 4
  useEffect(() => { box.current?.querySelector<HTMLElement>('h1')?.focus() }, [i])
  const finish = (tour: boolean) => done({ tab: ai || undefined, tour })
  const keys = settings.shortcuts
  const step = [
    <div key="0" className="gd-step">
      <Emblem size={78} /><h1 tabIndex={-1} id="gd-h">{t('Welcome to NEXUS')}</h1><p>{t('Your assistant and command centre for this computer. Let us set it up in a minute.')}</p>
      <ProfileEditor />
      <div className="set-row"><div><b>{t('Language')}</b></div><Select value={settings.language} label={t('Language')} options={[['en', 'English'], ['fr', 'Français']]} onChange={(language) => void save({ language })} /></div>
    </div>,
    <div key="1" className="gd-step">
      <Icon name="brain" size={54} stroke={1.2} /><h1 tabIndex={-1} id="gd-h">{t('Choose how NEXUS thinks')}</h1><p>{t('NEXUS can use an AI model on this computer, or an online provider you choose. Nothing is sent anywhere until you add an online provider.')}</p>
      <div className="wl-opts" role="radiogroup" aria-labelledby="gd-h">
        <button type="button" role="radio" aria-checked={ai === 'providers'} onClick={() => setAi('providers')}><Icon name="globe" size={30} /><b>{t('Connect an online provider')}</b><small>{t('Google Gemini has a free tier. OpenAI, Claude and compatible services work with your own API key.')}</small></button>
        <button type="button" role="radio" aria-checked={ai === 'local'} onClick={() => setAi('local')}><Icon name="cpu" size={30} /><b>{t('Use a local model')}</b><small>{t('Private and works offline. NEXUS looks for models you already have and suggests ones that fit this computer.')}</small></button>
      </div>
      <p className="hint">{ai ? t('The right settings page opens at the end of this guide.') : t('You can also decide later.')}</p>
    </div>,
    <div key="2" className="gd-step">
      <Icon name="keyboard" size={54} stroke={1.2} /><h1 tabIndex={-1} id="gd-h">{t('Always one key away')}</h1><p>{t('These shortcuts work in every application.')}</p>
      <ul className="gd-keys"><li><kbd>{keys.openApp || t('None')}</kbd><span><b>{t('Open NEXUS')}</b></span></li><li><kbd>{keys.quickAssistant || t('None')}</kbd><span><b>{t('Quick assistant')}</b><small>{t('A small window for one question, over whatever you are doing.')}</small></span></li><li><kbd>{keys.conversationMode || t('None')}</kbd><span><b>{t('Talk with NEXUS')}</b><small>{t('Speak and listen, without typing. Works inside NEXUS.')}</small></span></li></ul>
      <div className="set-row"><div><b>{t('Also when NEXUS is closed')}</b><small>{t('A tiny helper without a window starts with Windows and waits for the first two shortcuts. It uses a few megabytes and never goes online.')}</small></div><Switch checked={settings.backgroundShortcuts} label={t('Also when NEXUS is closed')} onChange={(v) => void save({ backgroundShortcuts: v })} /></div>
    </div>,
    <div key="3" className="gd-step">
      <Icon name="palette" size={54} stroke={1.2} /><h1 tabIndex={-1} id="gd-h">{t('Make it yours')}</h1><p>{t('Everything changes at once, so just try.')}</p>
      <LookPicker />
      <div className="set-row"><div><b>{t('Text size')}</b></div><div className="gd-size">{[0.9, 1, 1.15, 1.3].map((v) => <button key={v} type="button" aria-pressed={settings.textScale === v} aria-label={`${Math.round(v * 100)}%`} style={{ fontSize: `${14 * v}px` }} onClick={() => void save({ textScale: v })}>Aa</button>)}</div></div>
      <p className="hint">{t('Fonts, colour vision, contrast and more are in Settings, Accessibility.')}</p>
    </div>,
    <div key="4" className="gd-step">
      <Emblem size={78} variant="core" /><h1 tabIndex={-1} id="gd-h">{settings.userName ? t('Ready, {name}', { name: settings.userName }) : t('Ready')}</h1><p>{t('A short tour shows where everything is. You can start it again at any time from the help.')}</p>
      <div className="gd-end"><Button tone="primary" icon="play" onClick={() => finish(true)}>{t('Take the tour')}</Button><Button onClick={() => finish(false)}>{ai ? t('Set up the AI now') : t('Start using NEXUS')}</Button></div>
    </div>,
  ][i]
  return (
    <div ref={box} className="welcome guide" role="dialog" aria-modal="true" aria-labelledby="gd-h">
      <div className="panel f-main">
        <div className="gd-body">{step}</div>
        <footer>
          <button type="button" className="link" onClick={() => finish(false)}>{t('Skip')}</button>
          <span className="gd-dots" role="img" aria-label={t('Step {a} of {b}', { a: i + 1, b: last + 1 })}>{Array.from({ length: last + 1 }, (_, n) => <i key={n} className={cx(n === i && 'on')} />)}</span>
          <span className="bar-row">{i > 0 && <Button onClick={() => setI(i - 1)}>{t('Back')}</Button>}{i < last && <Button tone="primary" onClick={() => setI(i + 1)}>{t('Next')}</Button>}</span>
        </footer>
      </div>
    </div>
  )
}

const STOPS: { at: string; title: string; text: string }[] = [
  { at: '.side nav', title: 'Four screens', text: 'Dashboard, Assistant, System and Activity. Ctrl+1 to Ctrl+4 switch between them.' },
  { at: '.composer .field', title: 'Ask from anywhere', text: 'Type here on any screen. A slash shows commands, and files can simply be dropped.' },
  { at: '.composer .orb', title: 'Speak instead of typing', text: 'Press, speak, and pause. The voice can be your online provider or work offline.' },
  { at: '.quick', title: 'Quick commands', text: 'One click for frequent things. The pencil lets you choose your own six.' },
  { at: '.cards', title: 'Your computer at a glance', text: 'Live readings. Take any card by its title to move it, and drop it where you like.' },
  { at: '.search', title: 'Find everything', text: 'Conversations, notes, tasks, documents and every command. Ctrl+K opens it.' },
  { at: '.head-me', title: 'You', text: 'Your picture, name and all settings.' },
]
/** Points at the real interface. A part that this window size hides is left out. */
export function Tour({ done }: { done: () => void }) {
  const [list, setList] = useState<typeof STOPS>([])
  // After the first drawing, because the tour may begin together with a change of screen.
  useEffect(() => setList(STOPS.filter((s) => document.querySelector(s.at)?.checkVisibility())), [])
  const [i, setI] = useState(0)
  const [box, setBox] = useState<DOMRect | null>(null)
  const card = useRef<HTMLDivElement>(null)
  const s = list[i]
  useLayoutEffect(() => {
    const read = () => setBox(document.querySelector(s?.at ?? 'body')?.getBoundingClientRect() ?? null)
    document.querySelector(s?.at ?? 'body')?.scrollIntoView({ block: 'nearest' })
    read()
    window.addEventListener('resize', read)
    return () => window.removeEventListener('resize', read)
  }, [s])
  useEffect(() => { card.current?.querySelector<HTMLElement>('.primary')?.focus() }, [i])
  useEffect(() => { const h = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); done() } if (e.key === 'ArrowRight') setI((n) => Math.min(list.length - 1, n + 1)); if (e.key === 'ArrowLeft') setI((n) => Math.max(0, n - 1)) }; window.addEventListener('keydown', h, true); return () => window.removeEventListener('keydown', h, true) }, [done, list.length])
  if (!s || !box) return null
  const W = Math.min(320, innerWidth - 24), below = box.bottom + 190 < innerHeight, beside = !below && box.right + W + 24 < innerWidth && box.height > 200
  const left = beside ? box.right + 16 : Math.max(12, Math.min(innerWidth - W - 12, box.left + box.width / 2 - W / 2))
  const top = beside ? Math.max(12, box.top) : below ? box.bottom + 14 : Math.max(12, box.top - 184)
  return (
    <div className="tour" role="dialog" aria-modal="true" aria-labelledby="tr-h" aria-describedby="tr-p">
      <div className="tour-hole" style={{ left: box.left - 6, top: box.top - 6, width: box.width + 12, height: box.height + 12 }} />
      <div ref={card} className="tour-card" style={{ left, top, width: W }}>
        <h2 id="tr-h">{t(s.title)}</h2><p id="tr-p">{t(s.text)}</p>
        <footer><button type="button" className="link" onClick={done}>{t('End tour')}</button><small>{i + 1} / {list.length}</small>{i > 0 && <Button onClick={() => setI(i - 1)}>{t('Back')}</Button>}<Button tone="primary" onClick={() => (i + 1 < list.length ? setI(i + 1) : done())}>{i + 1 < list.length ? t('Next') : t('Done')}</Button></footer>
      </div>
    </div>
  )
}

const NEWS: [string, string, string][] = [
  ['speaker', 'A natural voice in every language', 'More than 300 online voices, free and without a daily limit. French is read by a French voice. The voices of Windows are only the backup without internet. The text that is read goes to Microsoft, and Settings, Voice changes that.'],
  ['wave', 'A small window for talking', 'Ctrl+Shift+M opens it over any program. Drag it anywhere, change its size, or shrink it to a round button.'],
  ['mic', 'Dictate into any program', 'Ctrl+Alt+M: speak, and tidy text appears where your cursor is.'],
  ['edit', 'Help with marked text', 'Mark text anywhere and press Ctrl+Alt+W: correct, shorten, translate or answer it, and put it back with one click.'],
  ['grid', 'Your own arrangement', 'Take cards by their title and drop them where you like. The sidebar goes to the right, to the left, or lies freely.'],
  ['search', 'Look into every file', 'Pages, tables, slides, pictures and recordings, without leaving NEXUS. Mark words or draw a frame and ask about it.'],
  ['document', 'Meeting notes', 'NEXUS writes down a call or a lesson and sums up decisions and tasks. The recording is never saved.'],
  ['refresh', 'Online first', 'Five online models are asked before one on this computer answers, and nobody waits a minute for a silent one any more.'],
]
export function News({ onClose }: { onClose: () => void }) {
  const { version, set, go } = useApp()
  return (
    <Dialog wide title={t('New in NEXUS {v}', { v: version })} onClose={onClose} footer={<><Button onClick={() => { onClose(); go('dashboard'); set({ tour: true }) }}>{t('Take the tour')}</Button><Button tone="primary" data-autofocus="" onClick={onClose}>{t('Continue')}</Button></>}>
      <ul className="news">{NEWS.map(([icon, a, b]) => <li key={a}><span className="ring flat"><Icon name={icon} size={22} /></span><div><b>{t(a)}</b><p>{t(b)}</p></div></li>)}</ul>
    </Dialog>
  )
}
