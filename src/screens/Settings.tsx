import { useCallback, useEffect, useState, type ReactNode } from 'react'
import { UpdatesView } from '../components/Dialogs'
import { Emblem, Icon } from '../components/Icon'
import { capText } from '../components/ModelPicker'
import { Button, cx, Empty, IconButton, Panel, Select, Switch } from '../components/ui'
import { bytes, pct, size } from '../lib/format'
import { t } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import { shortcutFrom, sameShortcut } from '../lib/shortcuts'
import type { Discovery, Folder, Hardware, Item, ModelInfo, Permission, Provider, Recommendation, Settings as S, ToolInfo, VoiceStatus } from '../lib/types'
import { speak, stopSpeaking, voices } from '../lib/voice'
import { onChanged, useApp } from '../store/app'

const Row = ({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) => (
  <div className="set-row"><div><b>{label}</b>{hint && <small>{hint}</small>}</div><div className="set-ctl">{children}</div></div>
)
function Toggle({ k, label, hint, disabled }: { k: keyof S; label: string; hint?: ReactNode; disabled?: boolean }) {
  const { settings, save } = useApp()
  return <Row label={label} hint={hint}><Switch checked={!!settings[k]} disabled={disabled} label={label} onChange={(v) => void save({ [k]: v })} /></Row>
}
function Choice<K extends keyof S>({ k, label, hint, options }: { k: K; label: string; hint?: ReactNode; options: [string, string][] }) {
  const { settings, save } = useApp()
  const kind = typeof settings[k]
  return <Row label={label} hint={hint}><Select value={String(settings[k])} label={label} options={options} onChange={(v) => void save({ [k]: kind === 'number' ? +v : kind === 'boolean' ? v === 'true' : v })} /></Row>
}
/** Saves when released, so dragging does not write on every pixel. */
function Range({ k, label, hint, min, max, step, show, live }: { k: keyof S; label: string; hint?: ReactNode; min: number; max: number; step: number; show: (v: number) => string; live?: (v: number) => void }) {
  const { settings, save } = useApp()
  const cur = settings[k] as number
  const [v, set] = useState(cur)
  useEffect(() => set(cur), [cur])
  const done = () => { if (v !== cur) void save({ [k]: v }) }
  return <Row label={label} hint={hint}><output>{show(v)}</output><input type="range" min={min} max={max} step={step} value={v} aria-label={label} aria-valuetext={show(v)} onChange={(e) => { set(+e.target.value); live?.(+e.target.value) }} onPointerUp={done} onKeyUp={done} onBlur={done} /></Row>
}
function Text({ k, label, hint, placeholder, area }: { k: keyof S; label: string; hint?: ReactNode; placeholder?: string; area?: boolean }) {
  const { settings, save } = useApp()
  const cur = String(settings[k] ?? '')
  const [v, set] = useState(cur)
  useEffect(() => set(cur), [cur])
  const p = { value: v, placeholder, 'aria-label': label, onChange: (e: { target: { value: string } }) => set(e.target.value), onBlur: () => v !== cur && void save({ [k]: v }) }
  return area ? <div className="set-row col"><div><b>{label}</b>{hint && <small>{hint}</small>}</div><textarea rows={4} {...p} /></div> : <Row label={label} hint={hint}><input {...p} /></Row>
}
const H = ({ children }: { children: ReactNode }) => <h2 className="set-h">{children}</h2>

function General() {
  return <><H>{t('Profile')}</H><Text k="userName" label={t('Your name')} hint={t('Used only to address you. It is included in prompts to the active model.')} placeholder={t('Optional')} />
    <Choice k="language" label={t('Language')} options={[['en', 'English'], ['fr', 'Français']]} /><Choice k="hour12" label={t('Time format')} options={[['true', '11:18 AM'], ['false', '11:18']]} />
    <H>{t('Startup')}</H><Choice k="startScreen" label={t('Opening screen')} options={[['dashboard', t('Dashboard')], ['assistant', t('Assistant')], ['system', t('System')], ['activity', t('Activity')]]} />
    <Toggle k="autostart" label={t('Start with Windows')} /><Toggle k="startMinimized" label={t('Start hidden in the system tray')} hint={t('Applies when NEXUS starts with Windows.')} /><Toggle k="closeToTray" label={t('Keep running when the window is closed')} hint={t('NEXUS stays in the system tray, so reminders and the quick assistant keep working.')} />
    <H>{t('Notifications')}</H><Toggle k="notifications" label={t('Windows notifications')} /><Toggle k="notifyReplies" label={t('Tell me when a reply finishes in the background')} /></>
}

function ProviderCard({ p, reload }: { p: Provider; reload: () => void }) {
  const { fail, toast, settings, save, open } = useApp()
  const [key, setKey] = useState(''), [url, setUrl] = useState(p.baseUrl), [name, setName] = useState(p.name)
  const [test, setTest] = useState<{ ok: boolean; text: string } | null>(null), [busy, setBusy] = useState(false)
  const [models, setModels] = useState<ModelInfo[] | null>(null)
  const changed = key.trim() !== '' || url !== p.baseUrl || name !== p.name
  const blocked = settings.localOnly && !p.local
  const put = async () => {
    try { await call('provider_save', { config: { id: p.id, kind: p.kind, name, baseUrl: url }, key: key || null }); setKey(''); reload(); toast(t('Saved.'), 'ok'); return true } catch (e) { fail(e); return false }
  }
  const check = async () => {
    if (changed && !(await put())) return
    setBusy(true); setTest(null)
    try { const m = await call<ModelInfo[]>('provider_models', { id: p.id }); setModels(m); setTest({ ok: true, text: t('Connected. {n} models available.', { n: m.length }) }) } catch (e) { setTest({ ok: false, text: toError(e).message }) }
    setBusy(false)
  }
  return (
    <section className={cx('prov', blocked && 'blocked')}>
      <header><b>{p.name}</b><i className={cx('tag', p.local ? 'green' : 'orange')}>{p.local ? t('LOCAL') : t('ONLINE')}</i>{settings.defaultProvider === p.id && <i className="tag blue">{t('DEFAULT')}</i>}<span className="grow" />
        <IconButton icon="trash" size={16} label={t('Remove {name}', { name: p.name })} onClick={() => open({ kind: 'confirm', title: t('Remove {name}?', { name: p.name }), body: t('Its connection settings and stored API key are deleted. Conversations stay.'), action: t('Remove'), danger: true, run: () => call('provider_delete', { id: p.id, onlyKey: false }).then(reload).catch(fail) })} /></header>
      {blocked && <p className="warn-line"><Icon name="shield" size={15} />{t('Blocked by local-only mode.')}</p>}
      <div className="form two">
        <label>{t('Name')}<input value={name} onChange={(e) => setName(e.target.value)} /></label><label>{t('Endpoint')}<input value={url} spellCheck={false} onChange={(e) => setUrl(e.target.value)} /></label>
        {(p.needsKey || p.kind === 'compatible' || p.kind === 'lmstudio') && <label className="full">{t('API key')}{p.key && <small> {t('stored in Windows Credential Manager, ending {k}', { k: p.key })}</small>}<input type="password" value={key} autoComplete="off" placeholder={p.key ? t('Enter a new key to replace it') : p.needsKey ? t('Paste your key') : t('Optional')} onChange={(e) => setKey(e.target.value)} /></label>}
      </div>
      <div className="bar-row"><Button tone="primary" disabled={!changed} onClick={() => void put()}>{t('Save')}</Button><Button icon="pulse" busy={busy} disabled={blocked} onClick={() => void check()}>{t('Test connection')}</Button>{p.key && <Button onClick={() => void call('provider_delete', { id: p.id, onlyKey: true }).then(reload).catch(fail)}>{t('Remove key')}</Button>}{test && <span className={test.ok ? 'ok-tx' : 'err'} role="status">{test.text}</span>}</div>
      {models && models.length > 0 && <div className="form"><label>{t('Default model')}<Select value={settings.defaultProvider === p.id ? (settings.defaultModel ?? '') : ''} label={t('Default model')} options={[['', t('Choose...')], ...models.map((m): [string, string] => [m.id, `${m.name}${capText(m) ? ` (${capText(m)})` : ''}`])]} onChange={(v) => v && void save({ defaultProvider: p.id, defaultModel: v })} /></label>{models[0].caps.inferred && <small className="hint">{t('This provider does not publish capabilities. They are estimated from the model name.')}</small>}</div>}
    </section>
  )
}
function Providers() {
  const { fail, settings, save } = useApp()
  const [list, set] = useState<Provider[] | null>(null), [kinds, setKinds] = useState<{ kind: string; name: string; baseUrl: string }[]>([])
  const load = useCallback(() => void call<Provider[]>('providers_list').then(set).catch(fail), [fail])
  useEffect(() => { load(); void call<typeof kinds>('provider_kinds').then(setKinds); return onChanged(['models'], load) }, [load])
  const opt = (v: number | null) => (v == null ? '' : String(v))
  return <><H>{t('Providers')}</H><p className="hint">{t('Online providers receive the messages, files and tool results of conversations that use them. Local providers keep everything on this computer.')}</p>
    {list?.map((p) => <ProviderCard key={p.id + p.baseUrl + p.name} p={p} reload={load} />)}
    <div className="add-prov">{kinds.filter((k) => k.kind === 'compatible' || !list?.some((p) => p.kind === k.kind)).map((k) => <Button key={k.kind} icon="plus" onClick={() => void call('provider_save', { config: { id: '', kind: k.kind, name: k.name, baseUrl: k.baseUrl }, key: null }).then(load).catch(fail)}>{k.name}</Button>)}</div>
    <H>{t('Generation')}</H><Choice k="effort" label={t('Reasoning effort')} hint={t('For models that reason. Higher is slower and more thorough.')} options={[['default', t('Model default')], ['low', t('Low')], ['medium', t('Medium')], ['high', t('High')]]} />
    <Row label={t('Temperature')} hint={t('Lower is more predictable. Ignored by models that do not accept it, including current Claude models.')}><Select value={opt(settings.temperature)} label={t('Temperature')} options={[['', t('Model default')], ...['0', '0.3', '0.7', '1', '1.5'].map((x): [string, string] => [x, x])]} onChange={(v) => void save({ temperature: v === '' ? null : +v })} /></Row>
    <Choice k="maxTokens" label={t('Longest reply')} options={[['1024', '1K'], ['2048', '2K'], ['4096', '4K'], ['8192', '8K'], ['16384', '16K'], ['32768', '32K']].map(([a, b]) => [a, t('{n} tokens', { n: b })])} />
    <Text k="persona" area label={t('Personality and instructions')} hint={t('Added to every conversation.')} placeholder={t('For example: Answer briefly. Explain code step by step.')} /></>
}

function Local() {
  const { fail, installs, settings, save, open, toast, pick } = useApp()
  const [d, setD] = useState<Discovery | null>(null), [r, setR] = useState<{ models: Recommendation[]; hardware: Hardware } | null>(null)
  const [custom, setCustom] = useState(''), [all, setAll] = useState(false), [scan, setScan] = useState(false)
  const load = useCallback(async (start = true) => { setScan(true); try { setD(await call<Discovery>('local_discover', { start })) } catch (e) { fail(e) } setScan(false) }, [fail])
  useEffect(() => { void load(); void call<typeof r>('local_recommend').then(setR).catch(fail); const off = onChanged(['models'], () => void load(false)); return off }, [load, fail])
  const ollama = d?.runtimes.find((x) => x.kind === 'ollama')
  const has = (id: string) => ollama?.models.some((m) => m.id === id)
  const install = (id: string, bytesNeeded?: number) => open({ kind: 'confirm', title: t('Install {m}?', { m: id }), body: `${bytesNeeded ? t('This downloads about {s} from the official Ollama library.', { s: size(bytesNeeded) }) : t('This downloads the model from the official Ollama library.')} ${t('NEXUS then tests it with a question and makes it your active model. By installing it you accept its licence.')}`, action: t('Install'), run: () => { void call('local_install', { model: id, activate: true }).catch(fail) } })
  const use = async (kind: string, name: string, base: string, m: ModelInfo) => {
    try {
      const ps = await call<Provider[]>('providers_list')
      const id = ps.find((p) => p.baseUrl.replace(/\/v1$/, '') === base.replace(/\/v1$/, ''))?.id ?? (await call<string>('provider_save', { config: { id: '', kind, name, baseUrl: base }, key: null }))
      await pick(id, m.id)
      toast(t('{m} is now the active model.', { m: m.name }), 'ok')
    } catch (e) { fail(e) }
  }
  const hw = r?.hardware
  const shown = r?.models.filter((m) => all || m.recommended)
  const tier = { lightweight: t('LIGHTWEIGHT'), balanced: t('BALANCED'), quality: t('HIGH QUALITY') }, fit = { great: t('Excellent fit'), good: t('Good fit'), slow: t('Will be slow'), no: t('Not enough memory') }
  const prog = (id: string) => { const p = installs[id]; return p && <div className="inst"><div className="bar cpu"><i style={{ width: p.total ? pct((p.done! / p.total) * 100) : '3%' }} /></div><small>{p.phase === 'downloading' && p.total ? [`${size(p.done!)} / ${size(p.total)}`, p.speed ? `${size(p.speed)}/s` : '', p.eta ? t('about {m} min left', { m: Math.max(1, Math.round(p.eta / 60)) }) : ''].filter(Boolean).join(' · ') : t({ preparing: 'Preparing', verifying: 'Verifying integrity', testing: 'Asking a test question', installing: 'Installing' }[p.phase] ?? p.phase)}</small><Button onClick={() => void call('job_cancel', { name: `install-${id}` })}>{t('Cancel')}</Button></div> }
  return <>
    <H>{t('This computer')}</H>
    {hw ? <p className="hw-line">{[`${bytes(hw.ramTotal)} ${t('memory')} (${t('{n} free', { n: bytes(hw.ramAvailable) })})`, ...hw.gpus.map((g) => `${g.name}${g.vram > 2 ** 28 ? ` ${bytes(g.vram)}` : ''}`), t('{n} free on disk', { n: bytes(hw.storageFree) })].join(' · ')}</p> : <div className="skeleton" />}
    <H>{t('Runtimes')}</H>
    <ul className="rows">{d?.runtimes.map((x) => <li key={x.baseUrl}><i className={cx('dot', !x.running && 'warn')} /><span className="grow"><b>{x.name}{x.version && ` ${x.version}`}</b><small>{x.running ? t('Running, {n} models', { n: x.models.length }) : x.installed ? t('Installed, not running') : t('Not installed')}</small></span>
      {x.kind === 'ollama' && !x.installed && (installs.runtime ? prog('runtime') : <Button tone="primary" icon="download" onClick={() => open({ kind: 'confirm', title: t('Install Ollama?'), body: t('NEXUS downloads the official installer from Ollama\'s GitHub releases (about 2 GB), checks its published checksum and signature, and installs it for your user account.'), action: t('Install'), run: () => { void call('runtime_install').catch(fail) } })}>{t('Install')}</Button>)}
      {x.kind === 'lmstudio' && x.installed && !x.running && <small className="hint">{t('Start its local server in LM Studio.')}</small>}</li>) ?? <li><div className="skeleton" /></li>}</ul>
    <div className="bar-row"><Button icon="refresh" busy={scan} onClick={() => void load()}>{t('Search again')}</Button><Button icon="branch" onClick={() => open({ kind: 'compare' })}>{t('Compare models')}</Button></div>
    <H>{t('Installed models')}</H>
    <ul className="rows">{d?.runtimes.flatMap((x) => x.models.map((m) => { const on = settings.defaultModel === m.id; return <li key={x.baseUrl + m.id}><Icon name="cpu" size={18} /><span className="grow"><b>{m.name}{!m.local && <i className="tag orange">{t('ONLINE')}</i>}{m.loaded && <i className="tag green">{t('LOADED')}</i>}</b><small>{[m.size ? size(m.size) : '', m.params, m.quant, capText(m)].filter(Boolean).join(' · ')}</small></span>
      {on ? <i className="tag blue">{t('ACTIVE')}</i> : <Button onClick={() => void use(x.kind, x.name, x.baseUrl, m)}>{t('Use')}</Button>}
      {x.kind === 'ollama' && (installs[m.id] ? prog(m.id) : <><IconButton icon="refresh" size={16} label={t('Update {m}', { m: m.name })} onClick={() => void call('local_install', { model: m.id, activate: false }).catch(fail)} /><IconButton icon="trash" size={16} label={t('Remove {name}', { name: m.name })} onClick={() => open({ kind: 'confirm', title: t('Remove {name}?', { name: m.name }), body: t('This frees {s}. Other applications that use Ollama will lose the model too.', { s: size(m.size ?? 0) }), action: t('Remove'), danger: true, run: () => call('local_remove', { model: m.id }).catch(fail) })} /></>)}</li> }))}</ul>
    {d && !d.runtimes.some((x) => x.models.length) && <Empty icon="cpu" title={t('No local models yet')}>{t('Choose one below. It keeps working without an internet connection.')}</Empty>}
    {ollama && ollama.models.length > 0 && <p className="hint">{t('Models use {s} on disk.', { s: size(ollama.models.reduce((a, m) => a + (m.size ?? 0), 0)) })}</p>}
    <H>{t('Recommended for this computer')}</H>
    <div className="recs">{shown?.map((m) => <section key={m.id} className={cx('rec', m.fit)}><header><i className="tag blue">{tier[m.tier]}</i>{m.recommended && <i className="tag green">{t('RECOMMENDED')}</i>}</header><b>{m.name}</b><small>{m.maker} · {m.params}</small><p>{t(m.note)}</p>
      <dl><div><dt>{t('Download')}</dt><dd>{size(m.size)}</dd></div><div><dt>{t('Memory needed')}</dt><dd>{size(m.memory)}</dd></div><div><dt>{t('Expected speed')}</dt><dd>{m.fit === 'no' ? '—' : t('about {n} tokens/s', { n: m.tokensPerSecond })}</dd></div><div><dt>{t('Abilities')}</dt><dd>{[t('text'), m.vision && t('images'), m.tools && t('tools')].filter(Boolean).join(', ')}</dd></div><div><dt>{t('Licence')}</dt><dd>{m.license}</dd></div></dl>
      <small className={cx('fit', m.fit)}>{fit[m.fit]}. {t(m.placement)}.</small>{installs[m.id] ? prog(m.id) : has(m.id) ? <span className="ok-tx"><Icon name="check" size={14} stroke={2.4} /> {t('Installed')}</span> : <Button tone="primary" icon="download" disabled={m.fit === 'no' || !ollama?.installed} onClick={() => install(m.id, m.size)}>{t('Install')}</Button>}</section>)}</div>
    <p className="hint">{t('Speed is an estimate from typical memory bandwidth, not a measurement.')}</p>
    <div className="bar-row"><Button onClick={() => setAll(!all)}>{all ? t('Show recommendations only') : t('Show all suggestions')}</Button><span className="grow" /><input value={custom} spellCheck={false} placeholder={t('Other model, for example qwen3.5:9b')} aria-label={t('Other model name')} onChange={(e) => setCustom(e.target.value)} /><Button icon="download" disabled={!custom.trim() || !ollama?.installed} onClick={() => install(custom.trim())}>{t('Install')}</Button></div>
    {custom && installs[custom] && prog(custom)}
    <H>{t('Model files')}</H><p className="hint">{t('GGUF files in these folders can be added to Ollama. LM Studio\'s folder is included automatically.')}</p>
    <ul className="rows">{settings.modelDirs.map((p) => <li key={p}><Icon name="folder" size={18} /><span className="grow">{p}</span><IconButton icon="close" size={14} label={t('Remove {name}', { name: p })} onClick={() => void save({ modelDirs: settings.modelDirs.filter((x) => x !== p) })} /></li>)}
      {d?.files.map((f) => <li key={f.path}><Icon name="document" size={18} /><span className="grow"><b>{f.name}</b><small>{size(f.size)}</small></span><Button onClick={() => void call<string>('local_import', { path: f.path }).then((n) => toast(t('{m} was added.', { m: n }), 'ok')).catch(fail)}>{t('Add')}</Button></li>)}</ul>
    <Button icon="folder" onClick={() => void call('model_dir_add').then(() => load(false)).catch(fail)}>{t('Add folder')}</Button>
    <H>{t('Runtime')}</H><Toggle k="autoStartRuntime" label={t('Start Ollama automatically')} hint={t('Only when a local model is active. NEXUS stops it again when it closes, unless it was already running.')} />
    <Choice k="contextTokens" label={t('Context length')} hint={t('How much of a conversation a local model can see. More needs more memory.')} options={[['4096', '4K'], ['8192', '8K'], ['16384', '16K'], ['32768', '32K'], ['65536', '64K'], ['131072', '128K']]} />
    <Choice k="keepAlive" label={t('Keep model in memory')} options={[['0', t('Unload at once')], ['5m', t('5 minutes')], ['30m', t('30 minutes')], ['2h', t('2 hours')], ['-1', t('Until closed')]]} />
    <Row label={t('Graphics acceleration')} hint={t('Automatic is right for most computers.')}><Select value={settings.gpuLayers == null ? 'auto' : settings.gpuLayers === 0 ? 'cpu' : 'max'} label={t('Graphics acceleration')} options={[['auto', t('Automatic')], ['cpu', t('Processor only')], ['max', t('Everything on the graphics card')]]} onChange={(v) => void save({ gpuLayers: v === 'auto' ? null : v === 'cpu' ? 0 : 999 })} /></Row></>
}

function Appearance() {
  return <><H>{t('Size')}</H><Range k="uiScale" label={t('Interface scale')} min={0.8} max={1.6} step={0.05} show={(v) => pct(v * 100)} /><Range k="textScale" label={t('Text size')} min={0.9} max={1.5} step={0.05} show={(v) => pct(v * 100)} />
    <H>{t('Light and motion')}</H><Range k="glow" label={t('Glow intensity')} min={0} max={1.5} step={0.1} show={(v) => pct(v * 100)} /><Toggle k="animations" label={t('Animations')} /><Choice k="reducedMotion" label={t('Reduce motion')} options={[['system', t('Follow Windows')], ['on', t('Always')], ['off', t('Never')]]} />
    <Choice k="globeQuality" label={t('Globe')} hint={t('A still globe uses almost no energy.')} options={[['high', t('High quality')], ['balanced', t('Balanced')], ['static', t('Still')], ['off', t('Off')]]} />
    <H>{t('Accessibility')}</H><Toggle k="highContrast" label={t('High contrast')} hint={t('Brighter text and borders on a darker background.')} /><Toggle k="hardwareAcceleration" label={t('Use the graphics card for drawing')} hint={t('Takes effect after a restart. Turn it off only if you see display faults.')} /></>
}

function Voice() {
  const { settings, save, fail, installs, open } = useApp()
  const [v, setV] = useState<VoiceStatus | null>(null), [mics, setMics] = useState<MediaDeviceInfo[]>([]), [tts, setTts] = useState<SpeechSynthesisVoice[]>([])
  const load = useCallback(() => void call<VoiceStatus>('voice_status').then(setV).catch(fail), [fail])
  useEffect(load, [load, settings.sttModel])
  useEffect(() => { window.addEventListener('nexus-install', load); return () => window.removeEventListener('nexus-install', load) }, [load])
  const devices = useCallback(() => void navigator.mediaDevices?.enumerateDevices().then((d) => setMics(d.filter((x) => x.kind === 'audioinput' && x.deviceId))), [])
  useEffect(() => { devices(); const f = () => setTts(voices()); f(); speechSynthesis?.addEventListener('voiceschanged', f); return () => { speechSynthesis?.removeEventListener('voiceschanged', f); stopSpeaking() } }, [devices])
  const ask = () => void navigator.mediaDevices.getUserMedia({ audio: true }).then((s) => { s.getTracks().forEach((x) => x.stop()); devices() }).catch(() => fail({ code: 'x', message: t('Microphone access is blocked. Allow it in Windows Settings, Privacy and security, Microphone.') }))
  const p = installs.voice, local = settings.sttEngine === 'local'
  return <><H>{t('Speech recognition')}</H><Choice k="sttEngine" label={t('Engine')} hint={local ? t('Your voice is recognised on this computer and the recording is deleted immediately.') : t('Recordings are sent to OpenAI with your API key.')} options={[['local', t('On this computer (Whisper)')], ['openai', t('Online (OpenAI)')]]} />
    {local && <><Choice k="sttModel" label={t('Recognition quality')} options={[['tiny', t('Fast (32 MB)')], ['base', t('Balanced (60 MB)')], ['small', t('Accurate (190 MB)')]]} />
      <Row label={t('Offline speech engine')} hint={v?.ready ? t('Installed and ready.') : v ? t('One-time download of {s} from the whisper.cpp project, verified by checksum.', { s: size(v.downloadSize) }) : undefined}>{p ? <><small>{p.total ? pct((p.done! / p.total) * 100) : '…'}</small><Button onClick={() => void call('job_cancel', { name: 'install-voice' })}>{t('Cancel')}</Button></> : v?.ready ? <span className="ok-tx"><Icon name="check" size={14} stroke={2.4} /> {t('Ready')}</span> : <Button tone="primary" icon="download" onClick={() => void call('voice_install').catch(fail)}>{t('Download')}</Button>}</Row>
      <Choice k="sttLanguage" label={t('Spoken language')} options={[['auto', t('Detect automatically')], ['en', 'English'], ['fr', 'Français'], ['es', 'Español'], ['de', 'Deutsch'], ['pt', 'Português'], ['it', 'Italiano'], ['sw', 'Kiswahili'], ['ar', 'العربية'], ['zh', '中文']]} /></>}
    <Row label={t('Microphone')} hint={mics.some((m) => m.label) ? undefined : t('Allow access once to see device names.')}>{mics.some((m) => m.label) ? <Select value={settings.micId} label={t('Microphone')} options={[['', t('Windows default')], ...mics.map((m): [string, string] => [m.deviceId, m.label])]} onChange={(x) => void save({ micId: x })} /> : <Button icon="mic" onClick={ask}>{t('Allow microphone')}</Button>}</Row>
    <Choice k="voiceMode" label={t('Microphone button')} options={[['toggle', t('Press once, stops after a pause')], ['hold', t('Hold to talk')]]} />
    <Row label={t('Listen for “Nexus”')} hint={t('Off by default. While on, the microphone stays open whenever the window is visible, a banner says so, and speech is recognised only on this computer.')}><Switch checked={settings.voiceActivation} disabled={!local || !v?.ready} label={t('Listen for “Nexus”')} onChange={(x) => (x ? open({ kind: 'confirm', title: t('Keep the microphone open?'), body: t('NEXUS will listen continuously while its window is visible and act on phrases that begin with “Nexus”. Audio never leaves this computer.'), action: t('Turn on'), run: () => save({ voiceActivation: true }) }) : void save({ voiceActivation: false }))} /></Row>
    <H>{t('Speech output')}</H><Toggle k="speakReplies" label={t('Read replies aloud')} /><Row label={t('Voice')} hint={t('Voices installed in Windows. They work offline.')}><Select value={settings.ttsVoice} label={t('Voice')} options={[['', t('Automatic')], ...tts.map((x): [string, string] => [x.voiceURI, x.name])]} onChange={(x) => void save({ ttsVoice: x })} /></Row>
    <Range k="ttsRate" label={t('Speed')} min={0.5} max={2} step={0.1} show={(x) => `${x.toFixed(1)}×`} /><div className="bar-row"><Button icon="speaker" onClick={() => speak(t('Hello, I am NEXUS. This is how I sound.'))}>{t('Listen to a sample')}</Button><Button icon="stop" onClick={stopSpeaking}>{t('Stop')}</Button></div></>
}

function Privacy() {
  const { fail, toast, open, settings } = useApp()
  const [tools, setTools] = useState<ToolInfo[]>([]), [folders, setFolders] = useState<Folder[]>([]), [mem, setMem] = useState<Item[]>([]), [text, setText] = useState(''), [busy, setBusy] = useState(false)
  const load = useCallback(() => { void call<ToolInfo[]>('tools_list').then(setTools); void call<Folder[]>('folders_list').then(setFolders); void call<Item[]>('items_list', { kind: 'memories' }).then(setMem) }, [])
  useEffect(() => { load(); return onChanged(['folders', 'memories'], load) }, [load, settings.toolPermissions])
  const done = (ok: boolean, m: string) => ok && toast(m, 'ok')
  return <><H>{t('Where your data goes')}</H><p className="hint">{t('Conversations, tasks, notes and history stay in a database on this computer. NEXUS has no telemetry and no account. It connects to the internet only to check GitHub for updates, to download what you ask for, and to reach online AI providers you add.')}</p>
    <Toggle k="localOnly" label={t('Local-only mode')} hint={t('Blocks every online AI provider and online speech recognition.')} /><Toggle k="saveConversations" label={t('Save conversations')} hint={t('When off, new conversations are deleted as soon as NEXUS closes.')} />
    <Choice k="retentionDays" label={t('Delete old conversations and activity')} hint={t('Pinned conversations are kept.')} options={[['0', t('Never')], ['7', t('After 7 days')], ['30', t('After 30 days')], ['90', t('After 90 days')], ['365', t('After a year')]]} />
    <Toggle k="diagnostics" label={t('Detailed local log')} hint={t('Adds technical events to a log file on this computer after a restart. It never contains messages or keys and is never sent anywhere.')} />
    <H>{t('Actions the assistant may take')}</H><Toggle k="toolsEnabled" label={t('Allow desktop actions')} hint={t('Models can only request the actions listed here. They cannot run commands.')} />
    <ul className="rows perms">{tools.map((x) => <li key={x.name}><span className="grow"><b>{t(x.title)}</b><small>{t(x.description)}</small></span><Select value={x.permission} label={t(x.title)} options={(x.risk === 'danger' ? [['ask', t('Always ask')], ['deny', t('Never')]] : [['allow', t('Allow')], ['ask', t('Ask first')], ['deny', t('Never')]]) as [Permission, string][]} onChange={(v) => void useApp.getState().save({ toolPermissions: { ...useApp.getState().settings.toolPermissions, [x.name]: v } })} /></li>)}</ul>
    <p className="hint">{t('Actions that read your files also ask first when the active model is online, unless you choose Allow.')}</p>
    <H>{t('Authorised folders')}</H><p className="hint">{t('The assistant can find and read documents only in these folders.')}</p>
    <ul className="rows">{folders.map((f) => <li key={f.id}><Icon name="folder" size={18} /><span className="grow"><b>{f.path}</b><small>{t('{n} documents indexed.', { n: f.docs })}</small></span><IconButton icon="close" size={14} label={t('Remove {name}', { name: f.path })} onClick={() => void call('folder_remove', { id: f.id }).catch(fail)} /></li>)}</ul>
    <div className="bar-row"><Button icon="folder" busy={busy} onClick={() => { setBusy(true); void call('folder_add').catch(fail).finally(() => setBusy(false)) }}>{t('Add folder')}</Button>{folders.length > 0 && <Button icon="refresh" busy={busy} onClick={() => { setBusy(true); void call<{ documents: number }>('index').then((r) => toast(t('{n} documents indexed.', { n: r.documents }), 'ok')).catch(fail).finally(() => setBusy(false)) }}>{t('Update index')}</Button>}</div>
    <Toggle k="knowledgeEnabled" label={t('Use my documents in answers')} hint={t('Adds matching excerpts to questions for local models. Online models have to ask through the search action.')} />
    <H>{t('Memory')}</H><Toggle k="memoryEnabled" label={t('Use remembered facts')} hint={t('Included in every conversation, also with online models.')} />
    <ul className="rows">{mem.map((m) => <li key={m.id}><span className="grow">{m.title}</span><IconButton icon="close" size={14} label={t('Forget {name}', { name: m.title })} onClick={() => void call('item_delete', { kind: 'memories', id: m.id }).catch(fail)} /></li>)}</ul>
    <form className="bar-row" onSubmit={(e) => { e.preventDefault(); if (text.trim()) void call('item_save', { kind: 'memories', item: { id: 0, title: text, body: '', updatedAt: 0 } }).then(() => setText('')).catch(fail) }}><input className="grow" value={text} placeholder={t('Something NEXUS should remember')} aria-label={t('New memory')} onChange={(e) => setText(e.target.value)} /><Button type="submit" disabled={!text.trim()}>{t('Add')}</Button></form>
    <H>{t('Your data')}</H><div className="bar-row wrap"><Button icon="download" onClick={() => void call<boolean>('data_backup').then((x) => done(x, t('Backup created.'))).catch(fail)}>{t('Back up')}</Button><Button icon="refresh" onClick={() => open({ kind: 'confirm', title: t('Restore a backup?'), body: t('Current data is replaced by the backup. A copy of the current data is kept next to the database.'), action: t('Choose file'), run: async () => { try { if (await call<boolean>('data_restore')) { toast(t('Backup restored.'), 'ok'); await useApp.getState().boot() } } catch (e) { fail(e) } } })}>{t('Restore')}</Button><Button icon="upload" onClick={() => void call<boolean>('data_export').then((x) => done(x, t('Data exported.'))).catch(fail)}>{t('Export as JSON')}</Button><Button tone="danger" icon="trash" onClick={() => open({ kind: 'clearData' })}>{t('Clear Data')}</Button></div>
    <p className="hint">{t('API keys are never part of a backup or an export.')}</p></>
}

function Monitoring() {
  const lim = (k: 'cpuAlert' | 'memAlert' | 'diskAlert', l: string) => <Range k={k} label={l} min={50} max={100} step={1} show={pct} />
  return <><H>{t('Measurements')}</H><Choice k="pollMs" label={t('Refresh every')} hint={t('Slower while the window is hidden.')} options={[['1000', t('1 second')], ['2000', t('2 seconds')], ['5000', t('5 seconds')], ['10000', t('10 seconds')]]} /><Choice k="historyDays" label={t('Keep history for')} options={[['7', t('7 days')], ['30', t('30 days')], ['90', t('90 days')], ['365', t('1 year')]]} /><Choice k="tempUnit" label={t('Temperature unit')} options={[['C', '°C'], ['F', '°F']]} />
    <H>{t('Alerts')}</H><Toggle k="alerts" label={t('Warn me about high usage')} hint={t('After a limit has been exceeded for several readings, at most every 15 minutes.')} />{lim('cpuAlert', 'CPU')}{lim('memAlert', t('Memory'))}{lim('diskAlert', t('Storage'))}<Range k="batteryAlert" label={t('Battery below')} min={5} max={50} step={1} show={pct} /></>
}

export const SHORTCUTS: [string, string][] = [['newConversation', 'New Conversation'], ['clearChat', 'Clear Chat'], ['search', 'Search everything'], ['dashboard', 'Dashboard'], ['assistant', 'Assistant'], ['system', 'System'], ['activity', 'Activity'], ['settings', 'Settings'], ['voice', 'Speak'], ['quickAssistant', 'Quick assistant, from any application']]
function Shortcuts() {
  const { settings, save } = useApp()
  const [rec, setRec] = useState<string | null>(null), [err, setErr] = useState('')
  const set = (id: string, keys: string) => {
    const other = SHORTCUTS.find(([k]) => k !== id && sameShortcut(settings.shortcuts[k], keys))
    if (keys && other) return setErr(t('{keys} is already used for “{name}”.', { keys, name: t(other[1]) }))
    setErr(''); setRec(null)
    void save({ shortcuts: { ...settings.shortcuts, [id]: keys } })
  }
  return <><H>{t('Keyboard shortcuts')}</H><p className="hint">{t('Select a shortcut, then press the new keys. Escape cancels and Backspace removes it.')}</p>{err && <p className="warn-line" role="alert"><Icon name="alert" size={15} />{err}</p>}
    <ul className="rows">{SHORTCUTS.map(([id, l]) => <li key={id}><span className="grow"><b>{t(l)}</b></span><button type="button" className={cx('keycap', rec === id && 'rec')} aria-label={t('{name}: {keys}. Change', { name: t(l), keys: settings.shortcuts[id] || t('none') })} onClick={() => { setErr(''); setRec(id) }} onBlur={() => setRec(null)}
      onKeyDown={(e) => { if (rec !== id) return; if (e.key === 'Tab') return; e.preventDefault(); e.stopPropagation(); if (e.key === 'Escape') return setRec(null); if (e.key === 'Backspace') return set(id, ''); const k = shortcutFrom(e.nativeEvent); if (k) set(id, k) }}>{rec === id ? t('Press keys...') : settings.shortcuts[id] || t('None')}</button></li>)}</ul>
    <Button icon="refresh" onClick={() => { setErr(''); void save({ shortcuts: {} }) }}>{t('Restore defaults')}</Button></>
}

function About() {
  const { version, repo, open } = useApp()
  const link = (path: string) => () => void call('link_open', { url: repo + path }).catch(useApp.getState().fail)
  return <div className="about"><Emblem size={96} /><div className="wordmark">NEXUS</div><div className="tagline">DIGITAL COMMAND CENTER</div><p>{t('Version {v}', { v: version })}</p>
    <div className="bar-row wrap"><Button icon="external" onClick={link('')}>GitHub</Button><Button icon="book" onClick={link('#readme')}>{t('Documentation')}</Button><Button icon="alert" onClick={link('/issues/new/choose')}>{t('Report an issue')}</Button><Button icon="document" onClick={() => open({ kind: 'licenses' })}>{t('Third-party notices')}</Button></div>
    <p className="hint">{t('Built with Tauri, Rust, React and SQLite. Typefaces: DINish, Iosevka and JetBrains Mono (SIL Open Font License). Land data: Natural Earth.')}</p></div>
}

const TABS: [string, string, string, () => ReactNode][] = [['general', 'sliders', 'General', General], ['providers', 'key', 'AI Providers', Providers], ['local', 'cpu', 'Local Models', Local], ['appearance', 'palette', 'Appearance', Appearance], ['voice', 'mic', 'Voice', Voice], ['privacy', 'shield', 'Privacy and Security', Privacy], ['monitor', 'pulse', 'System Monitor', Monitoring], ['shortcuts', 'keyboard', 'Keyboard Shortcuts', Shortcuts], ['updates', 'download', 'Updates', () => <><H>{t('Updates')}</H><UpdatesView /></>], ['about', 'info', 'About', About]]
export function Settings() {
  const { settingsTab, set } = useApp()
  const cur = TABS.find((x) => x[0] === settingsTab) ?? TABS[0]
  const View = cur[3]
  const move = (e: React.KeyboardEvent) => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (!d) return; e.preventDefault(); const n = TABS[(TABS.indexOf(cur) + d + TABS.length) % TABS.length][0]; set({ settingsTab: n }); document.getElementById(`st-${n}`)?.focus() }
  return (
    <Panel frame="main" className="settings">
      <header className="screen-head"><span className="pulse-orb"><Icon name="gear" size={32} /></span><div><h1>{t('SETTINGS')}</h1><p>{t('SYSTEM CONFIGURATION')}</p></div></header>
      <div className="set-in">
        <div role="tablist" aria-orientation="vertical" aria-label={t('Settings')} className="set-tabs" onKeyDown={move}>{TABS.map(([id, icon, l]) => <button key={id} id={`st-${id}`} type="button" role="tab" aria-selected={cur[0] === id} aria-controls="set-panel" tabIndex={cur[0] === id ? 0 : -1} onClick={() => set({ settingsTab: id })}><Icon name={icon} size={19} /><span>{t(l)}</span></button>)}</div>
        <div role="tabpanel" id="set-panel" aria-labelledby={`st-${cur[0]}`} className="set-body" key={cur[0]} tabIndex={0}><View /></div>
      </div>
    </Panel>
  )
}
