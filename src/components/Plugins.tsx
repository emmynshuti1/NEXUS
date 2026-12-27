import { useCallback, useEffect, useMemo, useState } from 'react'
import { t } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import type { Manifest, Plugin } from '../lib/types'
import { onChanged, useApp } from '../store/app'
import { Icon } from './Icon'
import { Button, cx, Dialog, Empty, IconButton, Select, Switch } from './ui'

const KINDS = ['Everyday', 'Knowledge', 'News', 'Home', 'Free time', 'Work', 'Money', 'Commands', 'Connected', 'Developers', 'Servers', 'Programs']
interface State { installed: Plugin[]; catalog: Manifest[] }
function usePlugins() {
  const [s, set] = useState<State | null>(null)
  const load = useCallback(() => void call<State>('plugins_list').then((x) => x && set(x)).catch(useApp.getState().fail), [])
  useEffect(() => { load(); return onChanged(['plugins'], load) }, [load])
  return s
}
const site = (url: string) => void call('link_open', { url }).catch(useApp.getState().fail)
/** Plugins that come with NEXUS are translated. The words of others stay as they were written. */
const say = (s: string, built: boolean) => (built ? t(s) : s)
/** What a plugin will do, in one line for each part. */
function Contents({ m, built }: { m: Manifest; built: boolean }) {
  return <ul className="pl-parts">{m.actions.map((a) => <li key={a.name}><Icon name={a.writes ? 'send' : a.open ? 'external' : 'bolt'} size={14} /><span><b>{say(a.title, built)}</b> {say(a.description, built)}</span></li>)}{m.commands.map((c) => <li key={c.key}><Icon name="chat" size={14} /><span><b>/{c.key}</b> {say(c.title, built)}</span></li>)}{m.server && <li><Icon name={m.server.url ? 'globe' : 'terminal'} size={14} /><span>{m.server.url ? t('Offers its actions through {host}.', { host: hostOf(m.server.url) }) : <>{t('Starts a program on this computer:')} <code>{[m.server.command, ...m.server.args].join(' ')}</code></>}</span></li>}</ul>
}
const hostOf = (u: string) => { try { return new URL(u).host } catch { return u } }
/** Where the words of a request go to, so nobody has to guess. */
const hosts = (m: Manifest) => [...new Set([...m.actions.map((a) => a.request?.url || a.open), m.server?.url ?? ''].filter((u) => u.startsWith('https://')).map(hostOf))]

export function PluginsView() {
  const s = usePlugins(), { fail, settings, open } = useApp()
  const [q, setQ] = useState(''), [kind, setKind] = useState(''), [busy, setBusy] = useState(''), [set_, setSet] = useState<string | null>(null), [look, setLook] = useState<Manifest | null>(null), [more, setMore] = useState<'read' | 'make' | 'find' | ''>('')
  if (!s) return <div className="skeleton tall" />
  const have = new Set(s.installed.filter((p) => p.source === 'built-in').map((p) => p.id)), low = q.trim().toLowerCase()
  const fits = (m: Manifest) => !low || `${m.name} ${t(m.name)} ${t(m.description)} ${m.actions.map((a) => `${a.title} ${t(a.title)} ${a.words}`).join(' ')} ${m.commands.map((c) => `${c.key} ${t(c.title)}`).join(' ')}`.toLowerCase().includes(low)
  const list = s.catalog.filter((m) => !have.has(m.id) && (!kind || m.category === kind) && fits(m))
  const add = async (m: Manifest) => {
    setBusy(m.id)
    try { const id = await call<string>('plugin_add', { id: m.id }); if (m.options.some((o) => !o.optional)) setSet(id) } catch (e) { fail(e) }
    setBusy('')
  }
  // A program of its own can do everything the user can do, so it is never started without a clear yes.
  const press = (m: Manifest) => (m.server?.command ? open({ kind: 'confirm', title: t('Add {name}?', { name: m.name }), body: `${t('This plugin starts a program on this computer. It is loaded from the internet and can do everything you can do.')}\n\n${[m.server.command, ...m.server.args].join(' ')}`, action: t('Add'), run: () => add(m) }) : void add(m))
  return <>
    <h2 className="set-h">{t('Your plugins')}</h2><p className="hint">{t('Plugins give NEXUS further actions and commands. Just ask for what you need: NEXUS chooses the right one by itself.')}</p>
    {s.installed.length ? <ul className="rows pl-own">{s.installed.map((p) => <Installed key={p.id} p={p} onOptions={() => setSet(p.id)} />)}</ul> : <Empty icon="layers" title={t('No plugins yet')}>{t('Add some from the list below. Every one can be removed again.')}</Empty>}
    {settings.localOnly && <p className="warn-line"><Icon name="shield" size={15} />{t('Local-only mode is on, so plugins that use the internet rest.')}</p>}
    <h2 className="set-h">{t('Add more')}</h2>
    <div className="cal-ways">
      {([['search', t('Find in the directory'), t('Thousands of plugins that others have made for AI programs.'), 'find'], ['clip', t('File or address'), t('A plugin file, the address of a server, or the settings of another AI program.'), 'read'], ['edit', t('Make your own'), t('Connect any web service with a small form.'), 'make']] as const).map(([icon, a, b, id]) => <button key={id} type="button" className="cal-way" onClick={() => setMore(id)}><Icon name={icon} size={26} /><b>{a}</b><small>{b}</small></button>)}
    </div>
    <h2 className="set-h">{t('Ready to use')}</h2>
    <div className="bar-row"><input className="grow" type="search" value={q} placeholder={t('Find a plugin')} aria-label={t('Find a plugin')} onChange={(e) => setQ(e.target.value)} /><Select value={kind} label={t('Kind')} options={[['', t('All kinds')], ...KINDS.filter((k) => s.catalog.some((m) => m.category === k)).map((k): [string, string] => [k, t(k)])]} onChange={setKind} /></div>
    <div className="pl-grid">{list.map((m) => <section key={m.id} className="pl-card"><header><Icon name={m.icon} size={22} /><b>{t(m.name)}</b></header><p>{t(m.description)}</p><footer><button type="button" className="link" onClick={() => setLook(m)}>{t('Details')}</button><span className="grow" />{m.options.some((o) => !o.optional) && <small>{t('needs your key')}</small>}<Button icon="plus" busy={busy === m.id} onClick={() => press(m)}>{t('Add')}</Button></footer></section>)}</div>
    {!list.length && <p className="hint">{low ? t('No plugin matches. Try the directory above.') : t('You have added all of them.')}</p>}
    {set_ && s.installed.some((p) => p.id === set_) && <Options p={s.installed.find((p) => p.id === set_)!} onClose={() => setSet(null)} />}
    {look && <Dialog title={t(look.name)} onClose={() => setLook(null)} footer={<>{look.homepage && <Button icon="external" onClick={() => site(look.homepage)}>{t('Website')}</Button>}<Button tone="primary" icon="plus" onClick={() => { const m = look; setLook(null); press(m) }}>{t('Add')}</Button></>}><p>{t(look.description)}</p><Contents m={look} built />{hosts(look).length > 0 && <p className="hint">{t('Your words for these actions are sent to: {hosts}.', { hosts: hosts(look).join(', ') })}</p>}</Dialog>}
    {more === 'read' && <Read onClose={() => setMore('')} onAdded={setSet} />}
    {more === 'find' && <Directory onClose={() => setMore('')} onAdded={setSet} />}
    {more === 'make' && <Maker onClose={() => setMore('')} />}
  </>
}

function Installed({ p, onOptions }: { p: Plugin; onOptions: () => void }) {
  const { fail, open, toast } = useApp(), built = p.source === 'built-in', [busy, set] = useState(false), [wide, setWide] = useState(false)
  const again = () => { set(true); void call('plugin_refresh', { id: p.id }).then(() => toast(t('The plugin works.'), 'ok')).catch(fail).finally(() => set(false)) }
  return (
    <li className={cx(!p.enabled && 'off')}><Icon name={p.icon || 'layers'} size={20} /><span className="grow"><b>{built ? t(p.name) : p.name}{!built && <i className="tag blue">{p.source === 'own' ? t('YOURS') : t('ADDED BY YOU')}</i>}</b>
      <small>{p.missing.length ? <span className="err">{t('Still needs: {what}', { what: p.options.filter((o) => p.missing.includes(o.id)).map((o) => (built ? t(o.label) : o.label)).join(', ') })}</span> : p.error ? <span className="err">{p.error}</span> : built ? t(p.description) : p.description}</small>
      {wide && <div className="pl-wide">{p.tools.length > 0 && <ul className="pl-parts">{p.tools.map((x) => <li key={x.name}><Icon name={x.risk === 'danger' ? 'alert' : 'bolt'} size={14} /><span><b>{built ? t(x.title) : x.title}</b> {(built ? t(x.description) : x.description).slice(0, 220)}</span></li>)}</ul>}{p.commands.length > 0 && <ul className="pl-parts">{p.commands.map((c) => <li key={c.key}><Icon name="chat" size={14} /><span><b>/{c.key}</b> {built ? t(c.title) : c.title}</span></li>)}</ul>}
        {p.tools.some((x) => x.risk !== 'danger') && <div className="set-row"><div><b>{t('Act without asking')}</b><small>{t('Otherwise NEXUS asks before a plugin sends or changes something, and before every action of a plugin you have added yourself.')}</small></div><Switch checked={p.trusted} label={t('Act without asking')} onChange={(trusted) => void call('plugin_change', { id: p.id, patch: { trusted } }).catch(fail)} /></div>}
        <div className="bar-row wrap">{p.homepage && <Button icon="external" onClick={() => site(p.homepage)}>{t('Website')}</Button>}{p.server && <Button icon="refresh" busy={busy} onClick={again}>{t('Connect again')}</Button>}{!built && <Button icon="download" onClick={() => void call<boolean>('plugin_save', { id: p.id }).then((ok) => ok && toast(t('Plugin saved. You can give the file to others, your keys are not in it.'), 'ok')).catch(fail)}>{t('Save as file')}</Button>}</div></div>}</span>
      <button type="button" className="link" aria-expanded={wide} onClick={() => setWide(!wide)}>{wide ? t('Less') : t('Details')}</button>
      {p.options.length > 0 && <IconButton icon="key" size={16} label={t('Settings of {name}', { name: p.name })} onClick={onOptions} />}
      <Switch checked={p.enabled} label={t('Use {name}', { name: p.name })} onChange={(enabled) => void call('plugin_change', { id: p.id, patch: { enabled } }).catch(fail)} />
      <IconButton icon="trash" size={16} label={t('Remove {name}', { name: p.name })} onClick={() => open({ kind: 'confirm', title: t('Remove {name}?', { name: p.name }), body: t('Its keys and settings are deleted as well.'), action: t('Remove'), danger: true, run: () => call('plugin_remove', { id: p.id }).catch(fail) })} /></li>
  )
}

function Options({ p, onClose }: { p: Plugin; onClose: () => void }) {
  const { toast } = useApp(), built = p.source === 'built-in'
  const [v, set] = useState<Record<string, string>>(() => Object.fromEntries(p.options.filter((o) => !o.secret).map((o) => [o.id, p.optionsSet[o.id] ?? '']))), [busy, setBusy] = useState(false), [err, setErr] = useState('')
  const save = async () => {
    setBusy(true); setErr('')
    // A field for a key that stays empty keeps the stored key.
    const options = Object.fromEntries(Object.entries(v).filter(([k, x]) => x.trim() || !p.options.find((o) => o.id === k)?.secret))
    try { await call('plugin_change', { id: p.id, patch: { options } }); toast(t('Saved.'), 'ok'); onClose() } catch (e) { setErr(toError(e).message) }
    setBusy(false)
  }
  return (
    <Dialog title={say(p.name, built)} onClose={onClose} footer={<><Button onClick={onClose}>{t('Later')}</Button><Button tone="primary" busy={busy} onClick={() => void save()}>{t('Save')}</Button></>}>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void save() }}>{p.options.map((o, i) => <label key={o.id}>{say(o.label, built)}{o.optional && <small> ({t('may stay empty')})</small>}<input type={o.secret ? 'password' : 'text'} data-autofocus={i ? undefined : ''} value={v[o.id] ?? ''} autoComplete="off" spellCheck={false} placeholder={o.secret && p.optionsSet[o.id] ? t('Stored, ending {k}', { k: p.optionsSet[o.id] }) : o.placeholder} onChange={(e) => set({ ...v, [o.id]: e.target.value })} />{o.help && <small className="hint">{say(o.help, built)}</small>}</label>)}
        {p.homepage && <button type="button" className="link" onClick={() => site(p.homepage)}>{p.homepage}</button>}
        <p className="hint">{t('Keys are kept in Windows Credential Manager on this computer only.')}</p>{err && <p className="err" role="alert">{err}</p>}<button type="submit" hidden /></form>
    </Dialog>
  )
}

/** One found plugin with everything it wants to do, and the question whether to add it. */
function Offer({ m, text, onAdded }: { m: Manifest; text?: string; onAdded: (id: string) => void }) {
  const { fail, toast, open } = useApp(), [busy, set] = useState(false), [wide, setWide] = useState(false)
  const add = async () => { set(true); try { const id = await call<string>('plugin_install', { manifest: m, source: 'file', text: text ?? null }); toast(t('{name} was added.', { name: m.name }), 'ok'); onAdded(id) } catch (e) { fail(e) } set(false) }
  const press = () => (m.server?.command ? open({ kind: 'confirm', title: t('Add {name}?', { name: m.name }), body: `${t('This plugin starts a program on this computer. It can do everything you can do, so add it only if you trust its maker.')}\n\n${[m.server.command, ...m.server.args].join(' ')}`, action: t('Add'), danger: true, run: add }) : void add())
  return <section className="cal-found"><header><Icon name={m.icon || 'layers'} size={22} /><div className="grow"><b>{m.name}</b><small>{[m.author, m.server?.command ? t('program on this computer') : m.server ? hostOf(m.server.url) : ''].filter(Boolean).join(' · ')}</small></div><Button tone="primary" icon="plus" busy={busy} onClick={press}>{t('Add')}</Button></header>{m.description && <p>{m.description}</p>}{wide ? <><Contents m={m} built={false} />{m.homepage && <button type="button" className="link" onClick={() => site(m.homepage)}>{m.homepage}</button>}</> : <button type="button" className="link" onClick={() => setWide(true)}>{t('Details')}</button>}</section>
}
function Read({ onClose, onAdded }: { onClose: () => void; onAdded: (id: string) => void }) {
  const [text, set] = useState(''), [list, setList] = useState<Manifest[]>([]), [err, setErr] = useState('')
  const read = async (x: string) => { setErr(''); setList([]); try { setList(await call<Manifest[]>('plugin_read', { text: x })) } catch (e) { setErr(toError(e).message) } }
  const pick = async () => { try { const x = await call<string | null>('plugin_pick'); if (x) { set(x); await read(x) } } catch (e) { setErr(toError(e).message) } }
  const added = (id: string, m: Manifest) => { const rest = list.filter((x) => x !== m); setList(rest); if (!rest.length) { onClose(); if (m.options.length) onAdded(id) } }
  return (
    <Dialog wide title={t('File or address')} onClose={onClose}>
      <p className="hint">{t('NEXUS understands its own plugin files, MCP servers, and the settings of Claude Desktop, VS Code and other AI programs.')}</p>
      <form className="form" onSubmit={(e) => { e.preventDefault(); void read(text) }}><label>{t('Paste an address or the text of a file')}<textarea data-autofocus="" rows={5} value={text} spellCheck={false} placeholder={'https://example.com/mcp'} onChange={(e) => set(e.target.value)} /></label><div className="bar-row"><Button type="submit" tone="primary" disabled={!text.trim()}>{t('Look')}</Button><Button icon="folder" onClick={() => void pick()}>{t('Choose file')}</Button></div></form>
      {err && <p className="err" role="alert">{err}</p>}{list.map((m) => <Offer key={m.id + m.name} m={m} text={text} onAdded={(id) => added(id, m)} />)}
    </Dialog>
  )
}
/** The official directory of MCP servers. */
function Directory({ onClose, onAdded }: { onClose: () => void; onAdded: (id: string) => void }) {
  const [q, set] = useState(''), [list, setList] = useState<Manifest[] | null>(null), [busy, setBusy] = useState(false), [err, setErr] = useState('')
  const find = async () => { setBusy(true); setErr(''); try { setList(await call<Manifest[]>('plugin_search', { text: q })) } catch (e) { setErr(toError(e).message) } setBusy(false) }
  return (
    <Dialog wide title={t('Find in the directory')} onClose={onClose}>
      <p className="hint">{t('The open directory of MCP, in which anybody can publish. NEXUS has not checked these plugins, so it always asks before it uses them.')}</p>
      <form className="bar-row" onSubmit={(e) => { e.preventDefault(); void find() }}><input className="grow" data-autofocus="" type="search" value={q} placeholder={t('For example calendar, maps, database')} aria-label={t('Find a plugin')} onChange={(e) => set(e.target.value)} /><Button type="submit" tone="primary" icon="search" busy={busy} disabled={!q.trim()}>{t('Search')}</Button></form>
      {err && <p className="err" role="alert">{err}</p>}{list && !list.length && <Empty icon="search" title={t('Nothing was found')}>{t('Try one English word.')}</Empty>}
      {list?.map((m, i) => <Offer key={i} m={m} onAdded={(id) => { if (m.options.some((o) => !o.optional)) { onClose(); onAdded(id) } }} />)}
    </Dialog>
  )
}

/** Words in braces in an address become the things NEXUS fills in. */
export const placeholders = (url: string) => [...new Set([...url.matchAll(/\{([a-z][\w-]*)\}/gi)].map((m) => m[1]))]
export function compose(v: { name: string; does: string; url: string; header: string; writes: boolean; body: string; hints: Record<string, string> }): Partial<Manifest> {
  const names = placeholders(`${v.url} ${v.body}`), [address, query] = v.url.trim().split(/\?(.*)/s)
  let body: unknown = null
  if (v.writes && v.body.trim()) { try { body = JSON.parse(v.body) } catch { body = v.body } }
  return {
    name: v.name.trim(), description: v.does.trim(), icon: 'edit', version: '1.0.0',
    options: v.header.trim() ? [{ id: 'key', label: v.header.trim(), help: '', placeholder: '', default: '', secret: true, optional: false }] : [],
    actions: [{ name: v.name, title: v.name.trim(), description: v.does.trim(), words: '', writes: v.writes, open: '', required: names, parameters: Object.fromEntries(names.map((n) => [n, { type: 'string', description: v.hints[n]?.trim() || n }])),
      request: { method: v.writes ? 'POST' : 'GET', url: address, query: Object.fromEntries((query ?? '').split('&').filter(Boolean).map((p) => { const [k, ...x] = p.split('='); return [dec(k), dec(x.join('='))] })), headers: v.header.trim() ? { [v.header.trim()]: '{option.key}' } : {}, body }, result: { path: '', fields: [], limit: 0 } }],
  }
}
const dec = (s: string) => { try { return decodeURIComponent(s.replaceAll('+', ' ')) } catch { return s } }
function Maker({ onClose }: { onClose: () => void }) {
  const { toast } = useApp()
  const [v, set] = useState({ name: '', does: '', url: '', header: '', writes: false, body: '', hints: {} as Record<string, string> }), [key, setKey] = useState(''), [args, setArgs] = useState<Record<string, string>>({})
  const [out, setOut] = useState<{ ok: boolean; text: string } | null>(null), [busy, setBusy] = useState(''), names = useMemo(() => placeholders(`${v.url} ${v.body}`), [v.url, v.body])
  const put = (p: Partial<typeof v>) => set({ ...v, ...p }), ready = v.name.trim() && v.does.trim() && v.url.trim()
  const attempt = async () => { setBusy('try'); try { setOut({ ok: true, text: await call<string>('plugin_try', { manifest: compose(v), args, options: key ? { key } : {} }) }) } catch (e) { setOut({ ok: false, text: toError(e).message }) } setBusy('') }
  const save = async () => { setBusy('save'); try { const id = await call<string>('plugin_install', { manifest: compose(v), source: 'own', text: null }); if (key) await call('plugin_change', { id, patch: { options: { key } } }); toast(t('{name} was added.', { name: v.name }), 'ok'); onClose() } catch (e) { setOut({ ok: false, text: toError(e).message }) } setBusy('') }
  return (
    <Dialog wide title={t('Make your own')} onClose={onClose} footer={<><Button icon="play" busy={busy === 'try'} disabled={!ready || names.some((n) => !args[n]?.trim())} onClick={() => void attempt()}>{t('Try it')}</Button><Button tone="primary" busy={busy === 'save'} disabled={!ready} onClick={() => void save()}>{t('Save')}</Button></>}>
      <form className="form" onSubmit={(e) => e.preventDefault()}>
        <label>{t('Name')}<input data-autofocus="" value={v.name} maxLength={60} placeholder={t('For example Bus times')} onChange={(e) => put({ name: e.target.value })} /></label>
        <label>{t('What does it do, and when should NEXUS use it?')}<input value={v.does} maxLength={400} placeholder={t('For example: Next buses at a stop. Use it for questions about buses.')} onChange={(e) => put({ does: e.target.value })} /></label>
        <label>{t('Address of the service')}<input value={v.url} spellCheck={false} placeholder="https://api.example.com/stops?name={stop}" onChange={(e) => put({ url: e.target.value })} /><small className="hint">{t('Write in braces what NEXUS should fill in, such as {example}.', { example: '{stop}' })}</small></label>
        {names.map((n) => <div key={n} className="form two"><label>{t('What is “{name}”?', { name: n })}<input value={v.hints[n] ?? ''} onChange={(e) => put({ hints: { ...v.hints, [n]: e.target.value } })} /></label><label>{t('Example for trying')}<input value={args[n] ?? ''} onChange={(e) => setArgs({ ...args, [n]: e.target.value })} /></label></div>)}
        <div className="set-row"><div><b>{t('It sends or changes something')}</b><small>{t('NEXUS then asks you before every use.')}</small></div><Switch checked={v.writes} label={t('It sends or changes something')} onChange={(writes) => put({ writes })} /></div>
        {v.writes && <label>{t('What is sent')}<textarea rows={3} value={v.body} spellCheck={false} placeholder={'{"text": "{message}"}'} onChange={(e) => put({ body: e.target.value })} /></label>}
        <div className="form two"><label>{t('Name of the key field, if there is one')}<input value={v.header} spellCheck={false} placeholder="X-Api-Key" onChange={(e) => put({ header: e.target.value })} /></label>{v.header.trim() && <label>{t('Key')}<input type="password" autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} /></label>}</div>
      </form>
      {out && <pre className={cx('pl-out', !out.ok && 'err')} role="status">{out.text}</pre>}
    </Dialog>
  )
}

/** Commands of the added plugins, for the menu that opens with a slash. */
let commands: { key: string; title: string; prompt: string }[] = []
export const pluginCommands = () => commands
export async function loadCommands() {
  const s = await call<State>('plugins_list').catch(() => null)
  commands = (s?.installed ?? []).filter((p) => p.enabled).flatMap((p) => p.commands.map((c) => ({ key: `/${c.key}`, title: p.source === 'built-in' ? t(c.title) : c.title, prompt: c.prompt })))
}
