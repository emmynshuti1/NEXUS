import { useCallback, useEffect, useState } from 'react'
import { pct, size } from '../lib/format'
import { t } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import type { Choice, EngineOffer, InstallProgress, Setup } from '../lib/types'
import { onChanged, useApp } from '../store/app'
import { Icon } from './Icon'
import { Button, cx, Dialog, Select } from './ui'

const KEY_PAGE = 'https://aistudio.google.com/apikey'

/** A download in words: how much, how fast, how long. */
export function progressText(p: InstallProgress): string {
  if (p.phase === 'downloading' && p.total) return [`${size(p.done!)} / ${size(p.total)}`, p.speed ? `${size(p.speed)}/s` : '', p.eta ? t('about {m} min left', { m: Math.max(1, Math.round(p.eta / 60)) }) : ''].filter(Boolean).join(' · ')
  return t({ preparing: 'Preparing', downloading: 'Preparing', verifying: 'Verifying integrity', testing: 'Asking a test question', installing: 'Installing' }[p.phase] ?? p.phase)
}
export const installEngine = (id: string) => void call('engine_install', { model: id }).catch((e) => { if (toError(e).code !== 'cancelled') useApp.getState().fail(e) })

function useSetup() {
  const [s, set] = useState<Setup | null>(null), { settings, online } = useApp()
  const load = useCallback(() => void call<Setup>('setup_check').then((x) => x && set(x)).catch(useApp.getState().fail), [])
  useEffect(() => { load(); window.addEventListener('nexus-install', load); const off = onChanged(['models'], load); return () => { window.removeEventListener('nexus-install', load); off() } }, [load, settings.defaultModel, settings.localOnly, online])
  return s
}

/** The free way through the internet, step by step. The key is recognised, tried and stored without further questions. */
function Online({ s }: { s: Setup }) {
  const { fail, toast, save } = useApp()
  const [key, setKey] = useState(''), [busy, setBusy] = useState(false), [err, setErr] = useState('')
  const connect = async (k: string) => {
    setBusy(true); setErr('')
    try { const c = await call<Choice>('setup_connect', { key: k }); setKey(''); toast(t('{name} is connected and answered.', { name: c.service }), 'ok') } catch (e) { setErr(toError(e).message) }
    setBusy(false)
  }
  const paste = async () => { try { const x = (await call<string>('clipboard_text')).trim(); if (!x || /\s/.test(x)) return setErr(t('There is no key among the copied things. Copy it on the page first.')); setKey(x); await connect(x) } catch (e) { fail(e) } }
  return (
    <section className="su-way" aria-labelledby="su-on"><header><Icon name="globe" size={30} /><div><h3 id="su-on">{t('Free, through the internet')}</h3><small>{t('Google Gemini. Takes about a minute.')}</small></div></header>
      {s.localOnly ? <><p className="hint">{t('Local-only mode is on, so online models are not used.')}</p><Button onClick={() => void save({ localOnly: false })}>{t('Turn off local-only mode')}</Button></> : <>
        <ol><li><span>{t('Open the page of Google and sign in.')}</span><Button icon="external" onClick={() => void call('link_open', { url: KEY_PAGE }).catch(fail)}>{t('Open the page')}</Button></li>
          <li><span>{t('Press “Create API key” there, then copy the key.')}</span></li>
          <li><span>{t('Come back and press Paste.')}</span><Button icon="copy" busy={busy} onClick={() => void paste()}>{t('Paste')}</Button></li></ol>
        <form className="su-key" onSubmit={(e) => { e.preventDefault(); if (key.trim()) void connect(key) }}><input type="password" value={key} autoComplete="off" spellCheck={false} placeholder={t('Or type the key here')} aria-label={t('API key')} onChange={(e) => { setKey(e.target.value); setErr('') }} /><Button type="submit" disabled={!key.trim()} busy={busy}>{t('Connect')}</Button></form>
        {err && <p className="err" role="alert">{err}</p>}
        <small className="hint">{t('Keys of OpenAI, Claude, Groq, OpenRouter and others work here too. What you write is sent to the service, and with a free key Google may use it to improve its products.')}</small></>}
    </section>
  )
}
/** The private way: one press, and NEXUS downloads the engine with a model that fits this computer. */
function Here({ s }: { s: Setup }) {
  const { installs } = useApp()
  const [own, setOwn] = useState('')
  const o: EngineOffer | undefined = s.offers.find((x) => x.id === own) ?? s.offers.find((x) => x.recommended) ?? s.offers[0]
  const id = s.offers.find((x) => installs[x.id])?.id, p = id ? installs[id] : null
  if (!o) return null
  return (
    <section className="su-way" aria-labelledby="su-here"><header><Icon name="cpu" size={30} /><div><h3 id="su-here">{t('Private, on this computer')}</h3><small>{t('Works without internet. NEXUS installs everything itself.')}</small></div></header>
      {p ? <div className="su-prog" role="status"><div className="bar cpu"><i style={{ width: p.total ? pct((p.done! / p.total) * 100) : '3%' }} /></div><small>{progressText(p)}</small><p className="hint">{t('You can go on using NEXUS. If it is closed, the download continues at the next start.')}</p><Button onClick={() => void call('job_cancel', { name: `install-${id}` })}>{t('Cancel')}</Button></div> : <>
        <Select value={o.id} label={t('Model')} options={s.offers.map((x): [string, string] => [x.id, `${x.name}${x.recommended ? ` (${t('recommended')})` : ''}`])} onChange={setOwn} />
        <p>{t(o.note)}</p>
        {!o.fits && <p className="warn-line"><Icon name="alert" size={15} />{t('This computer has too little memory or free space for this model.')}</p>}
        {o.ready ? <Button tone="primary" icon="check" onClick={() => void call('engine_choose', { model: o.id }).catch(useApp.getState().fail)}>{t('Use')}</Button>
          : <Button tone="primary" icon="download" disabled={!o.fits || !s.internet} onClick={() => installEngine(o.id)}>{t('Install for me ({s})', { s: size(o.size) })}</Button>}
        <small className="hint">{t('A free model of Alibaba (Apache 2.0 licence) and the engine llama.cpp, both verified by checksum. Nothing you write leaves this computer.')}</small></>}
    </section>
  )
}
/** Everything else that is useful, with one press to repair it. */
function Rest({ s }: { s: Setup }) {
  const { installs, fail } = useApp()
  const [mic, setMic] = useState<boolean | null>(null), v = installs.voice
  useEffect(() => { void navigator.mediaDevices?.enumerateDevices().then((d) => setMic(d.some((x) => x.kind === 'audioinput'))).catch(() => setMic(false)) }, [])
  const row = (ok: boolean, title: string, text: string, act?: React.ReactNode) => <li><span className={cx('su-mark', ok && 'ok')}><Icon name={ok ? 'check' : 'info'} size={14} stroke={2.4} /></span><span className="grow"><b>{title}</b><small>{text}</small></span>{act}</li>
  const page = (p: string) => () => void call('windows_settings', { page: p }).catch(fail)
  return (
    <ul className="rows su-rest">
      {row(s.internet, t('Internet'), s.internet ? t('Connected') : t('Not connected. Models on this computer still work.'), !s.internet && <Button onClick={page('wifi')}>{t('Open Settings')}</Button>)}
      {row(s.hears, t('Speech recognition'), s.hears ? t('Installed and ready.') : t('Needed to speak instead of typing. An online model brings its own.'), !s.hears && (v ? <small role="status">{v.total ? pct((v.done! / v.total) * 100) : '…'}</small> : <Button icon="download" disabled={!s.internet} onClick={() => void call('voice_install').catch(fail)}>{t('Download ({s})', { s: size(s.hearsSize) })}</Button>))}
      {mic != null && row(mic, t('Microphone'), mic ? t('Found') : t('No microphone was found. Typing works as well.'), !mic && <Button onClick={page('sound')}>{t('Open Settings')}</Button>)}
      {s.diskFree < 5e9 && row(false, t('Free space'), t('Only {s} are free on the disk.', { s: size(s.diskFree) }), <Button onClick={page('storage')}>{t('Free up space')}</Button>)}
    </ul>
  )
}

export function SetupView({ brief, onAsk }: { brief?: boolean; onAsk?: () => void }) {
  const s = useSetup(), { draft } = useApp()
  if (!s) return <div className="skeleton tall" />
  return (
    <div className="setup">
      {s.ready ? <div className="su-ready" role="status"><Icon name="check" size={40} stroke={2} /><div><b>{t('NEXUS is ready')}</b><small>{t('{model} answers, {where}.', { model: s.offers.find((x) => x.id === s.model)?.name ?? s.model ?? '', where: s.local ? t('on this computer') : t('through {name}', { name: s.service ?? '' }) })}</small></div>{onAsk && draft.trim() && <Button tone="primary" icon="send" onClick={onAsk}>{t('Send my question')}</Button>}</div>
        : <div className="su-ways"><Online s={s} /><Here s={s} /></div>}
      {!brief && <><h3 className="set-h">{t('Also checked')}</h3><Rest s={s} /></>}
    </div>
  )
}

const QUIET = 'nexus-setup-quiet'
export const setupQuiet = () => localStorage.getItem(QUIET) === '1'
export function SetupDialog({ onClose }: { onClose: () => void }) {
  const { ai, draft, send, go } = useApp(), [quiet, setQuiet] = useState(setupQuiet)
  const none = ai.state === 'none'
  const ask = () => { onClose(); void send(draft).then((ok) => ok && go('assistant')) }
  return (
    <Dialog wide className="setup-dialog" title={none ? t('Let us get NEXUS ready') : t('Setup')} onClose={onClose} footer={<>{none && <label className="check"><input type="checkbox" checked={quiet} onChange={(e) => { setQuiet(e.target.checked); localStorage.setItem(QUIET, e.target.checked ? '1' : '0') }} />{t('Do not show this at the start')}</label>}<Button onClick={() => { onClose(); go('settings', 'local') }}>{t('All models')}</Button><Button tone={none ? undefined : 'primary'} onClick={onClose}>{none ? t('Later') : t('Done')}</Button></>}>
      {none && <p>{t('NEXUS needs an AI model before it can answer. Choose one of two ways, and NEXUS does the rest.')}</p>}
      <SetupView onAsk={ask} />
    </Dialog>
  )
}

/** Looks at every start for what is missing: takes what is already there, goes on with an interrupted download, or asks. */
export async function lookAround(quiet: boolean) {
  const { toast, open, modals, refreshAi } = useApp.getState()
  try {
    const found = await call<Choice | null>('setup_find')
    if (found) { await refreshAi(); return toast(t('NEXUS found {m} and uses it.', { m: found.model }), 'ok') }
    const s = await call<Setup | null>('setup_check')
    if (!s || s.ready) return
    if (s.wish) return installEngine(s.wish)
    if (!quiet && !setupQuiet() && !modals.length) open({ kind: 'setup' })
  } catch (e) { console.warn('setup', e) }
}

/** Says on every screen why there is no answer yet, and what to do about it. */
export function SetupBanner() {
  const { ai, installs, modals, open, ready } = useApp()
  if (!ready || ai.state !== 'none' || modals.some((m) => m.kind === 'setup')) return null
  const p = Object.values(installs).find((x) => x.model.startsWith('qwen'))
  return <div className="mic-banner setup-banner" role="status"><Icon name={p ? 'download' : 'brain'} size={15} />{p ? t('Installing the AI model: {p}', { p: p.phase === 'downloading' && p.total ? pct((p.done! / p.total) * 100) : progressText(p) }) : t('NEXUS cannot answer yet, because it has no AI model.')}<button type="button" onClick={() => open({ kind: 'setup' })}>{p ? t('Show') : t('Set it up')}</button></div>
}
