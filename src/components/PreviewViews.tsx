import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import hljs from 'highlight.js/lib/common'
import { useVirtualizer } from '@tanstack/react-virtual'
import { numberIn, sortRows, statsOf } from '../lib/facts'
import { bytes } from '../lib/format'
import { t } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import { Icon } from './Icon'
import { Markdown } from './Markdown'
import { cx, Select } from './ui'
import { invoke } from '@tauri-apps/api/core'

/* How each kind of file looks in the preview. What surrounds them is in Preview.tsx. */

/** An attachment that waits in the message field, or one of a message. */
export type Source = { id: number } | { message: number; index: number }
interface Run { x: string; b?: boolean; i?: boolean }
type Block = { t: 'head'; level: number; text: string } | { t: 'text'; runs: Run[]; list: boolean } | { t: 'table'; rows: string[][] } | { t: 'picture'; entry: string }
interface Sheet { name: string; total: number; columns: number; rows: string[][] }
interface Slide { title: string; lines: string[]; pictures: string[]; notes: string }
export interface Doc { name: string; ending: string; kind: string; size: number; view: 'image' | 'pages' | 'doc' | 'slides' | 'table' | 'archive' | 'media' | 'markdown' | 'code' | 'text'; here: boolean; text: string | null; truncated: boolean; changed: number | null; pages?: [number, number][]; blocks?: Block[]; slides?: Slide[]; sheets?: Sheet[]; entries?: { name: string; size: number }[] }
/** A word with its place: text, left, top, width, height as parts of the picture. */
type Word = [string, number, number, number, number]

export const raw = async (command: string, args: Record<string, unknown>): Promise<ArrayBuffer> => { try { const r = await invoke<ArrayBuffer | number[]>(command, args); return r instanceof ArrayBuffer ? r : new Uint8Array(r ?? []).buffer } catch (e) { throw toError(e) } }
const VIDEO = ['mp4', 'm4v', 'mov', 'mkv', 'webm', 'avi', 'wmv', '3gp', 'mpg', 'mpeg']
const MIME: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', svg: 'image/svg+xml', mp4: 'video/mp4', m4v: 'video/mp4', mov: 'video/mp4', webm: 'video/webm', mkv: 'video/webm', mp3: 'audio/mpeg', wav: 'audio/wav', m4a: 'audio/mp4', aac: 'audio/aac', flac: 'audio/flac', ogg: 'audio/ogg', oga: 'audio/ogg', opus: 'audio/ogg' }

/** The address of bytes from the core, given back when it is no longer shown. */
export function useBlob(load: (() => Promise<ArrayBuffer>) | null, type: string, key: string) {
  const [s, set] = useState<{ url: string; key: string } | null>(null), [bad, setBad] = useState(false)
  useEffect(() => {
    if (!load) return
    let on = true, url = ''
    setBad(false)
    load().then((b) => { if (!on || !b.byteLength) return; url = URL.createObjectURL(new Blob([b], { type })); set({ url, key }) }).catch(() => on && setBad(true))
    return () => { on = false; if (url) setTimeout(() => URL.revokeObjectURL(url), 500) }
  }, [key]) // eslint-disable-line react-hooks/exhaustive-deps
  return { url: s?.key === key || s ? s?.url : undefined, bad }
}

/** Marks every place where the searched words stand. */
function Marked({ text, find }: { text: string; find: string }) {
  const q = find.trim()
  if (q.length < 2) return <>{text}</>
  const low = text.toLowerCase(), needle = q.toLowerCase(), out: ReactNode[] = []
  let at = 0
  for (let i = low.indexOf(needle); i >= 0 && out.length < 4000; i = low.indexOf(needle, at)) { out.push(text.slice(at, i), <mark key={i}>{text.slice(i, i + q.length)}</mark>); at = i + q.length }
  return <>{out}{text.slice(at)}</>
}

/** A picture or a page, with the words Windows recognises in it lying over them, so that they can be selected and found. */
function Sheet({ src, page, url, ratio, width, find, cut, onCut, turn = 0, words: ask }: { src: Source; page?: number; url?: string; ratio: number; width: number; find: string; cut: boolean; onCut: (r: { x: number; y: number; w: number; h: number }, from: HTMLImageElement) => void; turn?: number; words: boolean }) {
  const [words, set] = useState<Word[][] | null>(null), img = useRef<HTMLImageElement>(null), [box, setBox] = useState<{ x: number; y: number; w: number; h: number } | null>(null)
  useEffect(() => { if (!ask || !url || words) return; let on = true; call<Word[][]>('preview_words', { source: src, page: page ?? null }).then((w) => on && set(w ?? [])).catch(() => on && set([])); return () => { on = false } }, [ask, !!url]) // eslint-disable-line react-hooks/exhaustive-deps
  const q = find.trim().toLowerCase(), height = width / ratio
  const hits = useMemo(() => new Map<string, boolean>(q.length < 2 || !words ? [] : words.flatMap((l, y) => { const line = l.map((w) => w[0].toLowerCase()); const all = line.join(' '), out: [string, boolean][] = []; let pos = 0; line.forEach((w, x) => { const from = pos, to = pos + w.length; for (let i = all.indexOf(q); i >= 0; i = all.indexOf(q, i + 1)) if (i < to && i + q.length > from) { out.push([`${y}.${x}`, i >= from]); break } pos = to + 1 }); return out })), [words, q])
  const down = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!cut || e.button !== 0) return
    e.preventDefault()
    const r = e.currentTarget.getBoundingClientRect(), x0 = (e.clientX - r.left) / r.width, y0 = (e.clientY - r.top) / r.height, el = e.currentTarget
    let b = { x: x0, y: y0, w: 0, h: 0 }
    el.setPointerCapture(e.pointerId)
    const move = (p: PointerEvent) => { const x = Math.min(1, Math.max(0, (p.clientX - r.left) / r.width)), y = Math.min(1, Math.max(0, (p.clientY - r.top) / r.height)); b = { x: Math.min(x, x0), y: Math.min(y, y0), w: Math.abs(x - x0), h: Math.abs(y - y0) }; setBox(b) }
    const up = () => { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up); setBox(null); if (b.w > 0.01 && b.h > 0.01 && img.current) onCut(b, img.current) }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', up)
  }
  return (
    <div className={cx('pv-sheet', cut && 'cut', turn % 180 !== 0 && 'side')} style={{ width, height, rotate: `${turn}deg`, margin: turn % 180 ? `${(width - height) / 2}px ${(height - width) / 2}px` : undefined }} onPointerDown={down}>
      {url ? <img ref={img} src={url} alt="" draggable={false} /> : <span className="spinner" />}
      {words && !cut && <div className="pv-words" lang="">{words.map((l, y) => <p key={y}>{l.map((w, x) => <span key={x} className={cx(hits.has(`${y}.${x}`) && 'hit', hits.get(`${y}.${x}`) && 'first')} style={{ left: `${w[1] * 100}%`, top: `${w[2] * 100}%`, width: `${w[3] * 100}%`, height: `${w[4] * 100}%`, fontSize: w[4] * height * 0.86 }}>{w[0]} </span>)}</p>)}</div>}
      {box && <i className="pv-box" style={{ left: `${box.x * 100}%`, top: `${box.y * 100}%`, width: `${box.w * 100}%`, height: `${box.h * 100}%` }} />}
    </div>
  )
}
export interface Look { src: Source; doc: Doc; find: string; zoom: number; turn: number; cut: boolean; onCut: (r: { x: number; y: number; w: number; h: number }, from: HTMLImageElement) => void; room: number }

export function Picture(p: Look) {
  const { url, bad } = useBlob(() => raw('preview_bytes', { source: p.src, entry: null }), MIME[p.doc.ending] ?? 'image/png', 'image')
  const [dim, set] = useState<{ w: number; h: number } | null>(null)
  useEffect(() => { if (!url) return; const i = new Image(); i.onload = () => set({ w: i.naturalWidth || 800, h: i.naturalHeight || 600 }); i.src = url }, [url])
  if (bad) return <p className="hint pad">{t('That picture could not be shown.')}</p>
  const fit = dim ? Math.min(p.room - 40, dim.w * 1.5) : 0
  return <div className="pv-scroll center">{dim ? <Sheet src={p.src} url={url} ratio={dim.w / dim.h} width={fit * p.zoom} find={p.find} cut={p.cut} onCut={p.onCut} turn={p.turn} words /> : <span className="spinner" />}</div>
}
/** How wide a page is drawn at 100%. */
export const pageWidth = (room: number) => Math.min(room - 44, 1000)
function Page({ p, n, size }: { p: Look; n: number; size: [number, number] }) {
  const ref = useRef<HTMLDivElement>(null), [near, set] = useState(false), width = pageWidth(p.room) * p.zoom
  useEffect(() => { const el = ref.current!, o = new IntersectionObserver(([e]) => { if (e.isIntersecting) { set(true); o.disconnect() } }, { root: el.closest('.pv-scroll'), rootMargin: '600px 0px' }); o.observe(el); return () => o.disconnect() }, [])
  // Drawn again in a finer resolution after zooming in, never for every small step.
  const px = Math.min(3600, Math.ceil((width * devicePixelRatio) / 400) * 400)
  const { url, bad } = useBlob(near ? () => raw('preview_page', { source: p.src, page: n, width: px }) : null, 'image/png', near ? `${n}.${px}` : '')
  return <div ref={ref} data-page={n} className="pv-page">{bad ? <p className="hint pad">{t('This page could not be drawn.')}</p> : <Sheet src={p.src} page={n} url={url} ratio={size[0] / size[1]} width={width} find={p.find} cut={p.cut} onCut={p.onCut} turn={p.turn} words={near} />}<small>{n + 1}</small></div>
}
export function Pages(p: Look) {
  return <div className="pv-scroll center" tabIndex={0}>{p.doc.pages!.map((s, i) => <Page key={i} p={p} n={i} size={s} />)}</div>
}
/** A small picture of a page, drawn when it comes into sight. */
export function Thumb({ src, n, size, on, pick }: { src: Source; n: number; size: [number, number]; on: boolean; pick: () => void }) {
  const ref = useRef<HTMLButtonElement>(null), [near, set] = useState(false)
  useEffect(() => { const el = ref.current!, o = new IntersectionObserver(([e]) => { if (e.isIntersecting) { set(true); o.disconnect() } }, { rootMargin: '200px 0px' }); o.observe(el); return () => o.disconnect() }, [])
  useEffect(() => { if (on) ref.current?.scrollIntoView({ block: 'nearest' }) }, [on])
  const { url } = useBlob(near ? () => raw('preview_page', { source: src, page: n, width: 240 }) : null, 'image/png', near ? `t${n}` : '')
  return <button ref={ref} type="button" className={cx('pv-thumb', on && 'on')} aria-current={on ? 'page' : undefined} aria-label={t('Page {n}', { n: n + 1 })} title={t('Page {n}', { n: n + 1 })} onClick={pick}><i style={{ aspectRatio: `${size[0]} / ${size[1]}` }}>{url && <img src={url} alt="" draggable={false} />}</i><span>{n + 1}</span></button>
}
function Inner({ src, entry }: { src: Source; entry: string }) {
  const { url } = useBlob(() => raw('preview_bytes', { source: src, entry }), MIME[entry.split('.').at(-1)!.toLowerCase()] ?? 'image/png', entry)
  return url ? <img className="pv-inner" src={url} alt={t('Picture in the document')} loading="lazy" /> : null
}
const Rows = ({ rows, find }: { rows: string[][]; find: string }) => <div className="pv-table"><table><tbody>{rows.slice(0, 400).map((r, y) => <tr key={y}>{r.map((c, x) => (y ? <td key={x}><Marked text={c} find={find} /></td> : <th key={x}><Marked text={c} find={find} /></th>))}</tr>)}</tbody></table></div>
export function WordDoc({ src, doc, find, zoom }: Look) {
  return <div className="pv-scroll"><article className="pv-paper" style={{ fontSize: `${zoom}rem` }}>{doc.blocks!.map((b, i) => b.t === 'head' ? <h3 key={i} data-l={b.level}><Marked text={b.text} find={find} /></h3>
    : b.t === 'text' ? <p key={i} className={cx(b.list && 'li')}>{b.runs.map((r, j) => { const x = <Marked text={r.x} find={find} />; return r.b ? <b key={j}>{r.i ? <em>{x}</em> : x}</b> : r.i ? <em key={j}>{x}</em> : <span key={j}>{x}</span> })}</p>
    : b.t === 'table' ? <Rows key={i} rows={b.rows} find={find} /> : <Inner key={i} src={src} entry={b.entry} />)}</article></div>
}
export function Slides({ src, doc, find, zoom }: Look) {
  return <div className="pv-scroll center" tabIndex={0}>{doc.slides!.map((s, i) => <section key={i} data-page={i} className="pv-slide" style={{ width: `min(100%, ${720 * zoom}px)`, fontSize: `${zoom}rem` }}><div>{s.title && <h3><Marked text={s.title} find={find} /></h3>}<div className="pv-slide-in">{s.lines.length > 0 && <ul>{s.lines.map((l, j) => <li key={j}><Marked text={l} find={find} /></li>)}</ul>}{s.pictures.slice(0, 4).map((x) => <Inner key={x} src={src} entry={x} />)}</div></div><small>{i + 1}</small>{s.notes && <p className="hint"><b>{t('Notes')}</b> {s.notes}</p>}</section>)}</div>
}
/** A table that can be sorted and filtered, with the sum and a drawing of the chosen column. */
export function Tables({ doc, find, zoom }: Look) {
  const [at, setAt] = useState(0), [by, setBy] = useState<{ c: number; down: boolean } | null>(null), [pick, setPick] = useState<number | null>(null)
  const sheet = doc.sheets![at], head = sheet.rows[0] ?? [], q = find.trim().toLowerCase()
  const rows = useMemo(() => { let r = sheet.rows.slice(1); if (q.length > 1) r = r.filter((x) => x.some((c) => c.toLowerCase().includes(q))); return by ? sortRows(r, by.c, by.down) : r }, [sheet, by, q])
  const box = useRef<HTMLDivElement>(null), v = useVirtualizer({ count: rows.length, getScrollElement: () => box.current, estimateSize: () => 31 * zoom, overscan: 12 })
  useEffect(() => { setBy(null); setPick(null) }, [at])
  useEffect(() => v.measure(), [zoom]) // eslint-disable-line react-hooks/exhaustive-deps
  const wide = Math.min(sheet.columns, 80), width = useMemo(() => Array.from({ length: wide }, (_, c) => Math.min(320, Math.max(74, 22 + 7.6 * Math.max(...sheet.rows.slice(0, 200).map((r) => Math.min(42, (r[c] ?? '').length)))))), [sheet, wide])
  const cols = `52px ${width.map((w) => `${w * zoom}px`).join(' ')}`, st = pick != null ? statsOf(rows.map((r) => r[pick] ?? '')) : null
  const show = (n: number) => n.toLocaleString(undefined, { maximumFractionDigits: 2 })
  return (
    <div className="pv-data" style={{ fontSize: `${0.86 * zoom}rem` }}>
      {doc.sheets!.length > 1 && <div className="tabs" role="tablist" aria-label={t('Sheets')}>{doc.sheets!.map((s, i) => <button key={i} type="button" role="tab" aria-selected={i === at} onClick={() => setAt(i)}>{s.name}</button>)}</div>}
      <div className="pv-grid" ref={box} tabIndex={0} role="table" aria-rowcount={rows.length} aria-label={sheet.name || doc.name}>
        <div className="pv-tr head" role="row" style={{ gridTemplateColumns: cols }}><span role="columnheader">#</span>{Array.from({ length: wide }, (_, c) => <button key={c} type="button" role="columnheader" className={cx(pick === c && 'on')} title={head[c]} aria-sort={by?.c === c ? (by.down ? 'descending' : 'ascending') : 'none'} onClick={() => { setPick(c); setBy(by?.c === c ? (by.down ? null : { c, down: true }) : { c, down: false }) }}>{head[c] || String.fromCharCode(65 + (c % 26))}{by?.c === c && <Icon name={by.down ? 'chevronDown' : 'chevronUp'} size={11} />}</button>)}</div>
        <div style={{ height: v.getTotalSize(), position: 'relative' }}>{v.getVirtualItems().map((r) => <div key={r.key} role="row" className="pv-tr" style={{ gridTemplateColumns: cols, transform: `translateY(${r.start}px)`, height: r.size }}><span role="cell">{r.index + 1}</span>{Array.from({ length: wide }, (_, c) => { const x = rows[r.index][c] ?? ''; return <span key={c} role="cell" title={x} className={cx(numberIn(x) != null && 'num', pick === c && 'on')}><Marked text={x} find={find} /></span> })}</div>)}</div>
        {!rows.length && <p className="hint pad">{t('Nothing found.')}</p>}
      </div>
      <footer>{sheet.total > sheet.rows.length ? t('The first {n} of {m} rows', { n: sheet.rows.length, m: sheet.total }) : t('{n} rows', { n: rows.length })}{st ? <><b title={head[pick!]}>{head[pick!]}</b>{st.numbers ? <><span>{t('Sum')} {show(st.sum)}</span><span>{t('Average')} {show(st.sum / st.numbers)}</span><span>{t('Lowest')} {show(st.min)}</span><span>{t('Highest')} {show(st.max)}</span><Bars values={st.values} /></> : <span>{t('{n} different values', { n: st.different })}</span>}</> : <span className="hint">{t('Click a column to sort it and see its sum.')}</span>}</footer>
    </div>
  )
}
/** Up to 60 values as small bars. More are put together. */
function Bars({ values }: { values: number[] }) {
  const n = Math.min(60, values.length), step = values.length / n, v = Array.from({ length: n }, (_, i) => { const s = values.slice(Math.floor(i * step), Math.max(Math.floor(i * step) + 1, Math.floor((i + 1) * step))); return s.reduce((a, b) => a + b, 0) / s.length }), hi = Math.max(0, ...v), lo = Math.min(0, ...v), k = 34 / (hi - lo || 1)
  return <svg className="pv-bars" width={n * 5} height="34" aria-hidden="true">{v.map((x, i) => <rect key={i} x={i * 5} width="4" y={x >= 0 ? (hi - x) * k : hi * k} height={Math.max(1, Math.abs(x) * k)} className={x < 0 ? 'neg' : ''} />)}</svg>
}
export function Archive({ src, doc, find }: Look) {
  const [open, set] = useState<string | null>(null), [text, setText] = useState<string | null>(null), [bad, setBad] = useState('')
  const q = find.trim().toLowerCase(), list = doc.entries!.filter((e) => !q || e.name.toLowerCase().includes(q)), picture = open && /\.(png|jpe?g|gif|webp)$/i.test(open)
  useEffect(() => { setText(null); setBad(''); if (open && !picture) call<string>('preview_entry', { source: src, entry: open }).then(setText).catch((e) => setBad(toError(e).message)) }, [open]) // eslint-disable-line react-hooks/exhaustive-deps
  return <div className="pv-arc"><ul>{list.length > 1500 && <li className="hint">{t('The first {n} of {m} files. Search to see others.', { n: 1500, m: list.length })}</li>}{list.slice(0, 1500).map((e) => <li key={e.name}><button type="button" className={cx(open === e.name && 'on')} title={e.name} onClick={() => set(e.name)}><Icon name={/\.(png|jpe?g|gif|webp)$/i.test(e.name) ? 'palette' : 'document'} size={15} /><span><Marked text={e.name} find={find} /></span><small>{bytes(e.size, 0)}</small></button></li>)}</ul><div className="pv-scroll">{!open ? <p className="hint pad">{t('{n} files. Choose one to look into it.', { n: doc.entries!.length })}</p> : picture ? <Inner key={open} src={src} entry={open} /> : bad ? <p className="hint pad">{bad}</p> : text == null ? <span className="spinner" /> : <pre className="pv-text">{text}</pre>}</div></div>
}
export function Media({ src, doc, find }: Look) {
  const video = VIDEO.includes(doc.ending), { url, bad } = useBlob(() => raw('preview_bytes', { source: src, entry: null }), MIME[doc.ending] ?? (video ? 'video/mp4' : 'audio/mpeg'), 'media'), [broken, set] = useState(false), [rate, setRate] = useState('1'), el = useRef<HTMLVideoElement & HTMLAudioElement>(null)
  useEffect(() => { if (el.current) el.current.playbackRate = +rate }, [rate, url])
  return <div className="pv-media">{bad || broken ? <p className="hint pad">{t('Windows plays this type only in another program. The words below were taken from it.')}</p> : url && <div>{video ? <video ref={el} src={url} controls onError={() => set(true)} /> : <audio ref={el} src={url} controls onError={() => set(true)} />}<Select value={rate} label={t('Speed')} options={[['0.75', '0.75×'], ['1', '1×'], ['1.25', '1.25×'], ['1.5', '1.5×'], ['2', '2×']]} onChange={setRate} /></div>}<div className="pv-scroll"><pre className="pv-text prose"><Marked text={doc.text ?? ''} find={find} /></pre></div></div>
}
/** Plain text or code. While it is read aloud, the line that is spoken is marked. */
export function Text({ doc, find, zoom, spoken }: Look & { spoken: number | null }) {
  const code = doc.view === 'code', text = doc.text ?? ''
  const html = useMemo(() => { if (!code || find.trim().length > 1 || text.length > 150_000) return null; try { return (hljs.getLanguage(doc.ending) ? hljs.highlight(text, { language: doc.ending }) : hljs.highlightAuto(text.slice(0, 40_000).length === text.length ? text : text)).value } catch { return null } }, [code, text, find, doc.ending])
  const lines = useMemo(() => text.split('\n'), [text]), n = lines.length
  useEffect(() => { document.querySelector('.pv-now')?.scrollIntoView({ block: 'center', behavior: 'smooth' }) }, [spoken])
  if (doc.view === 'markdown' && find.trim().length < 2 && spoken == null) return <div className="pv-scroll"><article className="pv-md" style={{ fontSize: `${zoom}rem` }}><Markdown text={text} /></article></div>
  if (code) return <div className="pv-scroll code"><div className="pv-code" style={{ fontSize: `${0.84 * zoom}rem` }}><pre aria-hidden="true">{lines.slice(0, 20_000).map((_, i) => i + 1).join('\n')}</pre>{html != null ? <pre className="hljs" dangerouslySetInnerHTML={{ __html: html }} /> : <pre><Marked text={text} find={find} /></pre>}</div></div>
  let at = 0
  return <div className="pv-scroll"><div className="pv-text prose" style={{ fontSize: `${0.95 * zoom}rem` }}>{(n > 6000 ? [text] : lines).map((l, i) => { const from = at; at += l.length + 1; return <p key={i} className={cx(spoken != null && spoken >= from && spoken < at && 'pv-now', /^\[(Page|Slide|Sheet|File) /.test(l) && 'pv-mark')}><Marked text={l || '\u00a0'} find={find} /></p> })}</div></div>
}
