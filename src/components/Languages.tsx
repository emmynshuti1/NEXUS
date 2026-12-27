import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { pct } from '../lib/format'
import { locale, t, tongue, TONGUES } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import { near, twelve } from '../lib/near'
import { onChanged, useApp } from '../store/app'
import { Icon } from './Icon'
import { Button, cx, Dialog, IconButton } from './ui'

interface Info { code: string; done: number; own: number }
function useInfo() {
  const [i, set] = useState<Record<string, Info>>({})
  const load = useCallback(() => void call<Info[]>('language_info').then((l) => set(Object.fromEntries((l ?? []).map((x) => [x.code, x])))).catch(() => {}), [])
  useEffect(() => { load(); return onChanged(['language'], load) }, [load])
  return i
}
/** The current language, and a press opens all of them. */
export function LanguageButton() {
  const { settings } = useApp(), [open, set] = useState(false)
  return <><Button icon="globe" onClick={() => set(true)} aria-label={`${t('Language')}: ${tongue(settings.language)?.own}`}>{tongue(settings.language)?.own ?? 'English'}</Button>{open && <Picker onClose={() => set(false)} />}</>
}
function Picker({ onClose }: { onClose: () => void }) {
  const { settings, save } = useApp(), info = useInfo(), [q, setQ] = useState(''), box = useRef<HTMLDivElement>(null)
  const names = useMemo(() => { const d = new Intl.DisplayNames([locale(), 'en'], { type: 'language' }); return Object.fromEntries(TONGUES.map((l) => { let n = l.name; try { const x = d.of(l.code); if (x && x !== l.code) n = x } catch { /* the English name */ } return [l.code, n] })) }, [])
  const low = q.trim().toLowerCase(), first = [...new Set([settings.language, ...near(), 'en'])]
  // The chosen language, those of Windows, those with a translation, and then the ones an AI model has to translate first.
  const rank = (c: string) => (first.includes(c) ? 0 : info[c]?.done ? 1 : 2), known = Object.keys(info).length > 0
  const list = TONGUES.filter((l) => !low || [l.own, l.name, names[l.code], l.code].some((x) => x.toLowerCase().includes(low))).sort((a, b) => (low ? 0 : rank(a.code) - rank(b.code)) || names[a.code].localeCompare(names[b.code], locale()))
  const cut = !low && known ? list.findIndex((l) => rank(l.code) === 2) : -1
  const pick = (language: string) => { onClose(); if (language !== settings.language) void save({ language, ...(settings.firstRunDone ? {} : { hour12: twelve(language) }) }) }
  const key = (e: React.KeyboardEvent) => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (!d) return; e.preventDefault(); const all = [...box.current!.querySelectorAll<HTMLElement>('input, .lg-list button')], i = all.indexOf(document.activeElement as HTMLElement); all[Math.max(0, Math.min(all.length - 1, i + d))]?.focus() }
  return (
    <Dialog title={t('{n} languages', { n: TONGUES.length })} onClose={onClose}>
      <div ref={box} onKeyDown={key}><input className="lg-find" type="search" data-autofocus="" value={q} placeholder={t('Find a language')} aria-label={t('Find a language')} onChange={(e) => setQ(e.target.value)} />
        <ul className="lg-list">{list.map((l, i) => <Fragment key={l.code}>{i === cut && <li className="lg-part">{t('Not translated yet. Choose one, and your AI model can translate it.')}</li>}<li><button type="button" className={cx(l.code === settings.language && 'on')} aria-pressed={l.code === settings.language} onClick={() => pick(l.code)}><b lang={l.code} dir="auto">{l.own}</b><span>{names[l.code]}</span>{info[l.code] && <small>{pct(info[l.code].done)}</small>}{l.code === settings.language && <Icon name="check" size={15} stroke={2.4} />}</button></li></Fragment>)}</ul>
        {!list.length && <p className="hint">{t('No language matches.')}</p>}
        <p className="hint">{t('The number says how much is translated. The rest is in English until your AI model completes it, see Settings, General.')}</p></div>
    </Dialog>
  )
}

/** Says how good the translation is, and offers two ways to make it better. */
export function LanguageCare() {
  const { settings, installs, ai, fail, toast, open } = useApp(), info = useInfo()[settings.language], [edit, setEdit] = useState(false)
  const l = tongue(settings.language), p = installs[`language-${settings.language}`]
  if (!l || l.code === 'en') return null
  const run = (everything: boolean) => void call<number>('language_improve', { code: l.code, everything }).then((n) => toast(t('{n} texts were translated.', { n }), 'ok')).catch((e) => { if (toError(e).code !== 'cancelled') fail(e) })
  const ask = () => open({ kind: 'confirm', title: t('Translate with your AI model?'), body: `${t('{model} translates the interface into {name}. Only the texts of the buttons are sent, nothing of yours. It takes a few minutes and up to {n} requests.', { model: ai.model ?? '', name: l.own, n: 65 })}`, action: t('Translate'), run: () => run((info?.done ?? 0) >= 99 || l.code !== 'fr') })
  return <div className="lg-care"><span className="grow">{l.code === 'fr' ? t('This translation was made with care by people.') : t('This translation was made by a machine and may contain mistakes. {n}% is translated.', { n: info?.done ?? 0 })}{info?.own ? ` ${t('{n} texts are yours.', { n: info.own })}` : ''}</span>
    {p ? <><small role="status">{pct(((p.done ?? 0) / (p.total || 1)) * 100)}</small><Button onClick={() => void call('job_cancel', { name: `install-language-${l.code}` })}>{t('Cancel')}</Button></> : l.code !== 'fr' && <Button icon="brain" disabled={ai.state === 'none'} onClick={ask}>{t('Improve with my AI model')}</Button>}
    <Button icon="edit" onClick={() => setEdit(true)}>{t('Correct texts')}</Button>{edit && <Editor code={l.code} onClose={() => setEdit(false)} />}</div>
}
function Editor({ code, onClose }: { code: string; onClose: () => void }) {
  const { fail, toast, open } = useApp(), [q, setQ] = useState(''), [list, set] = useState<{ key: string; text: string; own: boolean }[]>([])
  const load = useCallback(() => void call<typeof list>('language_texts', { code, find: q }).then((l) => set(l ?? [])).catch(fail), [code, q, fail])
  useEffect(() => { const h = setTimeout(load, 150); return () => clearTimeout(h) }, [load])
  // The new words appear when this window closes, because changing all texts would take the cursor away while typing.
  const changed = useRef(false), put = (key: string, text: string) => void call('language_correct', { code, key, text }).then(() => { changed.current = true; load() }).catch(fail)
  const done = () => { onClose(); if (changed.current) void useApp.getState().relearn() }
  return (
    <Dialog wide title={t('Correct texts')} onClose={done} footer={<><Button icon="folder" onClick={() => void call<[string, number] | null>('language_read').then((r) => { if (r) { changed.current = true; load(); toast(t('{n} texts were read.', { n: r[1] }), 'ok') } }).catch(fail)}>{t('Read a file')}</Button><Button icon="download" onClick={() => void call<boolean>('language_save', { code }).then((ok) => ok && toast(t('Saved.'), 'ok')).catch(fail)}>{t('Save as file')}</Button><span className="grow" /><Button icon="refresh" onClick={() => open({ kind: 'confirm', title: t('Take back all corrections?'), body: t('Your own texts for this language are deleted.'), action: t('Take back'), danger: true, run: () => call('language_reset', { code }).then(() => { changed.current = true; load() }).catch(fail) })}>{t('Take back all')}</Button><Button tone="primary" onClick={done}>{t('Done')}</Button></>}>
      <p className="hint">{t('Find a text you have seen and write it better. Your words go before the ones NEXUS brings. Send the file to the project on GitHub if everybody should have them.')}</p>
      <input className="lg-find" type="search" data-autofocus="" value={q} placeholder={t('Find a text')} aria-label={t('Find a text')} onChange={(e) => setQ(e.target.value)} />
      <ul className="lg-edit">{list.map((x) => <Line key={x.key} x={x} onSave={(v) => put(x.key, v)} />)}</ul>
    </Dialog>
  )
}
function Line({ x, onSave }: { x: { key: string; text: string; own: boolean }; onSave: (v: string) => void }) {
  const [v, set] = useState(x.text)
  useEffect(() => set(x.text), [x.text])
  const store = () => { if (v.trim() !== x.text) onSave(v) }
  return <li><label><small>{x.key}</small><input dir="auto" value={v} aria-label={x.key} onChange={(e) => set(e.target.value)} onBlur={store} onKeyDown={(e) => e.key === 'Enter' && store()} /></label>{x.own && <IconButton icon="refresh" size={14} label={t('Take back')} onClick={() => onSave('')} />}</li>
}
