import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import hljs from 'highlight.js/lib/common'
import { useVirtualizer } from '@tanstack/react-virtual'
import { facts, numberIn, sortRows, statsOf, type Fact } from '../lib/facts'
import { bytes, when } from '../lib/format'
import { t } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import type { Attachment } from '../lib/types'
import { detectLanguage, speakPart, stopSpeaking, useVoiceState } from '../lib/voice'
import { useApp } from '../store/app'
import { Icon } from './Icon'
import { Markdown } from './Markdown'
import { cx, IconButton, Select } from './ui'
import { invoke } from '@tauri-apps/api/core'

/** An attachment that waits in the message field, or one of a message. */
export type Source = { id: number } | { message: number; index: number }
interface Run { x: string; b?: boolean; i?: boolean }
type Block = { t: 'head'; level: number; text: string } | { t: 'text'; runs: Run[]; list: boolean } | { t: 'table'; rows: string[][] } | { t: 'picture'; entry: string }
interface Sheet { name: string; total: number; columns: number; rows: string[][] }
interface Slide { title: string; lines: string[]; pictures: string[]; notes: string }
interface Doc { name: string; ending: string; kind: string; size: number; view: 'image' | 'pages' | 'doc' | 'slides' | 'table' | 'archive' | 'media' | 'markdown' | 'code' | 'text'; here: boolean; text: string | null; truncated: boolean; changed: number | null; pages?: [number, number][]; blocks?: Block[]; slides?: Slide[]; sheets?: Sheet[]; entries?: { name: string; size: number }[] }
/** A word with its place: text, left, top, width, height as parts of the picture. */
type Word = [string, number, number, number, number]

const raw = async (command: string, args: Record<string, unknown>): Promise<ArrayBuffer> => { try { const r = await invoke<ArrayBuffer | number[]>(command, args); return r instanceof ArrayBuffer ? r : new Uint8Array(r ?? []).buffer } catch (e) { throw toError(e) } }
const VIDEO = ['mp4', 'm4v', 'mov', 'mkv', 'webm', 'avi', 'wmv', '3gp', 'mpg', 'mpeg']
const MIME: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', svg: 'image/svg+xml', mp4: 'video/mp4', m4v: 'video/mp4', mov: 'video/mp4', webm: 'video/webm', mkv: 'video/webm', mp3: 'audio/mpeg', wav: 'audio/wav', m4a: 'audio/mp4', aac: 'audio/aac', flac: 'audio/flac', ogg: 'audio/ogg', oga: 'audio/ogg', opus: 'audio/ogg' }

/** The address of bytes from the core, given back when it is no longer shown. */
function useBlob(load: (() => Promise<ArrayBuffer>) | null, type: string, key: string) {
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
  const hits = useMemo(() => new Set(q.length < 2 || !words ? [] : words.flatMap((l, y) => { const line = l.map((w) => w[0].toLowerCase()); const all = line.join(' '), out: string[] = []; let pos = 0; line.forEach((w, x) => { const from = pos, to = pos + w.length; for (let i = all.indexOf(q); i >= 0; i = all.indexOf(q, i + 1)) if (i < to && i + q.length > from) { out.push(`${y}.${x}`); break } pos = to + 1 }); return out })), [words, q])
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
      {words && !cut && <div className="pv-words" lang="">{words.map((l, y) => <p key={y}>{l.map((w, x) => <span key={x} className={cx(hits.has(`${y}.${x}`) && 'hit')} style={{ left: `${w[1] * 100}%`, top: `${w[2] * 100}%`, width: `${w[3] * 100}%`, height: `${w[4] * 100}%`, fontSize: w[4] * height * 0.86 }}>{w[0]} </span>)}</p>)}</div>}
      {box && <i className="pv-box" style={{ left: `${box.x * 100}%`, top: `${box.y * 100}%`, width: `${box.w * 100}%`, height: `${box.h * 100}%` }} />}
    </div>
  )
}
interface Look { src: Source; doc: Doc; find: string; zoom: number; turn: number; cut: boolean; onCut: (r: { x: number; y: number; w: number; h: number }, from: HTMLImageElement) => void; room: number; go: number | null; at: (n: number) => void }

function Picture(p: Look) {
  const { url, bad } = useBlob(() => raw('preview_bytes', { source: p.src, entry: null }), MIME[p.doc.ending] ?? 'image/png', 'image')
  const [dim, set] = useState<{ w: number; h: number } | null>(null)
  useEffect(() => { if (!url) return; const i = new Image(); i.onload = () => set({ w: i.naturalWidth || 800, h: i.naturalHeight || 600 }); i.src = url }, [url])
  if (bad) return <p className="hint pad">{t('That picture could not be shown.')}</p>
  const fit = dim ? Math.min(p.room - 40, dim.w * 1.5) : 0
  return <div className="pv-scroll center">{dim ? <Sheet src={p.src} url={url} ratio={dim.w / dim.h} width={fit * p.zoom} find={p.find} cut={p.cut} onCut={p.onCut} turn={p.turn} words /> : <span className="spinner" />}</div>
}
function Page({ p, n, size, seen }: { p: Look; n: number; size: [number, number]; seen: (n: number, on: boolean) => void }) {
  const ref = useRef<HTMLDivElement>(null), [near, set] = useState(false), width = Math.min(p.room - 44, 1000) * p.zoom
  useEffect(() => { const el = ref.current!, o = new IntersectionObserver(([e]) => { if (e.isIntersecting) set(true); seen(n, e.intersectionRatio > 0.3 || e.intersectionRect.height > 300) }, { rootMargin: '400px 0px', threshold: [0, 0.3, 0.6] }); o.observe(el); return () => o.disconnect() }, []) // eslint-disable-line react-hooks/exhaustive-deps
  // Drawn again in a finer resolution after zooming in, never for every small step.
  const px = Math.min(3600, Math.ceil((width * devicePixelRatio) / 400) * 400)
  const { url, bad } = useBlob(near ? () => raw('preview_page', { source: p.src, page: n, width: px }) : null, 'image/png', near ? `${n}.${px}` : '')
  return <div ref={ref} id={`pv-page-${n}`} className="pv-page">{bad ? <p className="hint pad">{t('This page could not be drawn.')}</p> : <Sheet src={p.src} page={n} url={url} ratio={size[0] / size[1]} width={width} find={p.find} cut={p.cut} onCut={p.onCut} words={near} />}<small>{n + 1}</small></div>
}
function Pages(p: Look) {
  const on = useRef(new Set<number>())
  const seen = useCallback((n: number, v: boolean) => { if (v) on.current.add(n); else on.current.delete(n); if (on.current.size) p.at(Math.min(...on.current)) }, []) // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (p.go != null) document.getElementById(`pv-page-${p.go}`)?.scrollIntoView({ block: 'start' }) }, [p.go])
  return <div className="pv-scroll center" tabIndex={0}>{p.doc.pages!.map((s, i) => <Page key={i} p={p} n={i} size={s} seen={seen} />)}</div>
}
function Inner({ src, entry }: { src: Source; entry: string }) {
  const { url } = useBlob(() => raw('preview_bytes', { source: src, entry }), MIME[entry.split('.').at(-1)!.toLowerCase()] ?? 'image/png', entry)
  return url ? <img className="pv-inner" src={url} alt={t('Picture in the document')} loading="lazy" /> : null
}
const Rows = ({ rows, find }: { rows: string[][]; find: string }) => <div className="pv-table"><table><tbody>{rows.slice(0, 400).map((r, y) => <tr key={y}>{r.map((c, x) => (y ? <td key={x}><Marked text={c} find={find} /></td> : <th key={x}><Marked text={c} find={find} /></th>))}</tr>)}</tbody></table></div>
function WordDoc({ src, doc, find, zoom }: Look) {
  return <div className="pv-scroll"><article className="pv-paper" style={{ fontSize: `${zoom}rem` }}>{doc.blocks!.map((b, i) => b.t === 'head' ? <h3 key={i} data-l={b.level}><Marked text={b.text} find={find} /></h3>
    : b.t === 'text' ? <p key={i} className={cx(b.list && 'li')}>{b.runs.map((r, j) => { const x = <Marked text={r.x} find={find} />; return r.b ? <b key={j}>{r.i ? <em>{x}</em> : x}</b> : r.i ? <em key={j}>{x}</em> : <span key={j}>{x}</span> })}</p>
    : b.t === 'table' ? <Rows key={i} rows={b.rows} find={find} /> : <Inner key={i} src={src} entry={b.entry} />)}</article></div>
}
function Slides({ src, doc, find, zoom, go }: Look) {
  useEffect(() => { if (go != null) document.getElementById(`pv-page-${go}`)?.scrollIntoView({ block: 'start' }) }, [go])
  return <div className="pv-scroll center" tabIndex={0}>{doc.slides!.map((s, i) => <section key={i} id={`pv-page-${i}`} className="pv-slide" style={{ width: `min(100%, ${720 * zoom}px)`, fontSize: `${zoom}rem` }}><div>{s.title && <h3><Marked text={s.title} find={find} /></h3>}<div className="pv-slide-in">{s.lines.length > 0 && <ul>{s.lines.map((l, j) => <li key={j}><Marked text={l} find={find} /></li>)}</ul>}{s.pictures.slice(0, 4).map((x) => <Inner key={x} src={src} entry={x} />)}</div></div><small>{i + 1}</small>{s.notes && <p className="hint"><b>{t('Notes')}</b> {s.notes}</p>}</section>)}</div>
}
/** A table that can be sorted and filtered, with the sum and a drawing of the chosen column. */
function Tables({ doc, find, zoom }: Look) {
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
function Archive({ src, doc, find }: Look) {
  const [open, set] = useState<string | null>(null), [text, setText] = useState<string | null>(null), [bad, setBad] = useState('')
  const q = find.trim().toLowerCase(), list = doc.entries!.filter((e) => !q || e.name.toLowerCase().includes(q)), picture = open && /\.(png|jpe?g|gif|webp)$/i.test(open)
  useEffect(() => { setText(null); setBad(''); if (open && !picture) call<string>('preview_entry', { source: src, entry: open }).then(setText).catch((e) => setBad(toError(e).message)) }, [open]) // eslint-disable-line react-hooks/exhaustive-deps
  return <div className="pv-arc"><ul>{list.slice(0, 1500).map((e) => <li key={e.name}><button type="button" className={cx(open === e.name && 'on')} title={e.name} onClick={() => set(e.name)}><Icon name={/\.(png|jpe?g|gif|webp)$/i.test(e.name) ? 'palette' : 'document'} size={15} /><span><Marked text={e.name} find={find} /></span><small>{bytes(e.size, 0)}</small></button></li>)}</ul><div className="pv-scroll">{!open ? <p className="hint pad">{t('{n} files. Choose one to look into it.', { n: doc.entries!.length })}</p> : picture ? <Inner key={open} src={src} entry={open} /> : bad ? <p className="hint pad">{bad}</p> : text == null ? <span className="spinner" /> : <pre className="pv-text">{text}</pre>}</div></div>
}
function Media({ src, doc, find }: Look) {
  const video = VIDEO.includes(doc.ending), { url, bad } = useBlob(() => raw('preview_bytes', { source: src, entry: null }), MIME[doc.ending] ?? (video ? 'video/mp4' : 'audio/mpeg'), 'media'), [broken, set] = useState(false), [rate, setRate] = useState('1'), el = useRef<HTMLVideoElement & HTMLAudioElement>(null)
  useEffect(() => { if (el.current) el.current.playbackRate = +rate }, [rate, url])
  return <div className="pv-media">{bad || broken ? <p className="hint pad">{t('Windows plays this type only in another program. The words below were taken from it.')}</p> : url && <div>{video ? <video ref={el} src={url} controls onError={() => set(true)} /> : <audio ref={el} src={url} controls onError={() => set(true)} />}<Select value={rate} label={t('Speed')} options={[['0.75', '0.75×'], ['1', '1×'], ['1.25', '1.25×'], ['1.5', '1.5×'], ['2', '2×']]} onChange={setRate} /></div>}<div className="pv-scroll"><pre className="pv-text prose"><Marked text={doc.text ?? ''} find={find} /></pre></div></div>
}
/** Plain text or code. While it is read aloud, the line that is spoken is marked. */
function Text({ doc, find, zoom, spoken }: Look & { spoken: number | null }) {
  const code = doc.view === 'code', text = doc.text ?? ''
  const html = useMemo(() => { if (!code || find.trim().length > 1 || text.length > 150_000) return null; try { return (hljs.getLanguage(doc.ending) ? hljs.highlight(text, { language: doc.ending }) : hljs.highlightAuto(text.slice(0, 40_000).length === text.length ? text : text)).value } catch { return null } }, [code, text, find, doc.ending])
  const lines = useMemo(() => text.split('\n'), [text]), n = lines.length
  useEffect(() => { document.querySelector('.pv-now')?.scrollIntoView({ block: 'center', behavior: 'smooth' }) }, [spoken])
  if (doc.view === 'markdown' && find.trim().length < 2 && spoken == null) return <div className="pv-scroll"><article className="pv-md" style={{ fontSize: `${zoom}rem` }}><Markdown text={text} /></article></div>
  if (code) return <div className="pv-scroll code"><div className="pv-code" style={{ fontSize: `${0.84 * zoom}rem` }}><pre aria-hidden="true">{lines.slice(0, 20_000).map((_, i) => i + 1).join('\n')}</pre>{html != null ? <pre className="hljs" dangerouslySetInnerHTML={{ __html: html }} /> : <pre><Marked text={text} find={find} /></pre>}</div></div>
  let at = 0
  return <div className="pv-scroll"><div className="pv-text prose" style={{ fontSize: `${0.95 * zoom}rem` }}>{(n > 6000 ? [text] : lines).map((l, i) => { const from = at; at += l.length + 1; return <p key={i} className={cx(spoken != null && spoken >= from && spoken < at && 'pv-now', /^\[(Page|Slide|Sheet|File) /.test(l) && 'pv-mark')}><Marked text={l || '\u00a0'} find={find} /></p> })}</div></div>
}

/** Looks at an attached file without leaving NEXUS: its pages, tables, pictures, sound and words, and asks about any part of it. */
export function Preview({ list, index, page, onClose }: { list: { source: Source; name: string }[]; index: number; page?: number; onClose: () => void }) {
  const { fail, set: put, go: open, send, toast } = useApp()
  const [at, setAt] = useState(index), src = list[at].source
  const [doc, setDoc] = useState<Doc | null>(null), [bad, setBad] = useState(''), [find, setFind] = useState(''), [zoom, setZoom] = useState(1), [turn, setTurn] = useState(0), [cut, setCut] = useState(false), [info, setInfo] = useState(true), [now, setNow] = useState(0), [jump, setJump] = useState<number | null>(null), [plain, setPlain] = useState(false)
  const [mark, setMark] = useState<{ text: string; x: number; y: number } | null>(null), [spoken, setSpoken] = useState<number | null>(null)
  const dialog = useRef<HTMLDialogElement>(null), body = useRef<HTMLDivElement>(null), [room, setRoom] = useState(900), speaking = useVoiceState((s) => s.speaking)
  useEffect(() => { const d = dialog.current!, back = document.activeElement as HTMLElement | null; if (!d.open) d.showModal(); return () => { stopSpeaking(); d.close(); back?.focus?.() } }, [])
  useEffect(() => { const o = new ResizeObserver(([e]) => setRoom(e.contentRect.width)); if (body.current) o.observe(body.current); return () => o.disconnect() }, [doc, info])
  useEffect(() => {
    let on = true
    setDoc(null); setBad(''); setFind(''); setZoom(1); setTurn(0); setCut(false); setNow(0); setPlain(false); setMark(null); setSpoken(null); stopSpeaking()
    call<Doc>('preview_open', { source: src }).then((d) => { if (!on) return; setDoc(d); setJump(at === index && page ? page - 1 : null) }).catch((e) => on && setBad(toError(e).message))
    return () => { on = false }
  }, [at]) // eslint-disable-line react-hooks/exhaustive-deps
  const zoomTo = (f: number) => setZoom((z) => Math.round(Math.min(5, Math.max(0.3, z * f)) * 100) / 100)
  useEffect(() => { const el = body.current; if (!el) return; const h = (e: WheelEvent) => { if (!e.ctrlKey) return; e.preventDefault(); e.stopPropagation(); zoomTo(e.deltaY < 0 ? 1.12 : 1 / 1.12) }; el.addEventListener('wheel', h, { passive: false }); return () => el.removeEventListener('wheel', h) }, [doc])
  const found = useMemo(() => (doc?.text ? facts(doc.text) : null), [doc]), lang = useMemo(() => (doc?.text ? detectLanguage(doc.text.slice(0, 6000), document.documentElement.lang || 'en').lang : 'en'), [doc])
  const hits = useMemo(() => { const q = find.trim().toLowerCase(); return q.length < 2 || !doc?.text ? 0 : doc.text.toLowerCase().split(q).length - 1 }, [find, doc])
  // The next place: a mark in the text, or a word on a page.
  const next = (way = 1) => { const all = [...(body.current?.querySelectorAll<HTMLElement>('mark, .hit') ?? [])]; if (!all.length) return; const i = all.findIndex((x) => x.classList.contains('here')); all[i]?.classList.remove('here'); const to = all[(i + way + all.length) % all.length]; to.classList.add('here'); to.scrollIntoView({ block: 'center', behavior: 'smooth' }) }
  const jumpTo = (word: string) => {
    setFind(word)
    // A long document shows the page on which the words stand.
    const text = doc?.text ?? '', i = text.toLowerCase().indexOf(word.toLowerCase()), p = [...text.slice(0, Math.max(0, i)).matchAll(/\[(?:Page|Slide) (\d+)\]/g)].at(-1)
    if (p) { setJump(null); setTimeout(() => setJump(+p[1] - 1), 0) }
    setTimeout(() => next(), 500)
  }
  const ask = (what: string, quote: string) => { onClose(); open('assistant'); void send(`${what}\n\n> ${quote.trim().slice(0, 6000).replace(/\n+/g, '\n> ')}\n\n(${doc?.name})`) }
  const draft = (text: string) => { onClose(); open('assistant'); put({ draft: text }); setTimeout(() => document.getElementById('composer')?.focus(), 80) }
  const choose = () => setTimeout(() => { const s = getSelection(), text = s?.toString().replace(/[ \t]+/g, ' ').trim() ?? ''; if (!s || text.length < 2 || !body.current?.contains(s.anchorNode)) return setMark(null); const r = s.getRangeAt(0).getBoundingClientRect(), d = dialog.current!.getBoundingClientRect(); setMark({ text, x: Math.min(d.width - 250, Math.max(250, r.left + r.width / 2 - d.left)), y: Math.max(64, r.top - d.top - 8) }) }, 0)
  const read = (text: string, from = 0) => { if (speaking) { stopSpeaking(); return setSpoken(null) } void speakPart(text, (n) => setSpoken(from + n)).finally(() => setSpoken(null)) }
  const onCut = (r: { x: number; y: number; w: number; h: number }, img: HTMLImageElement) => {
    const c = document.createElement('canvas'), w = img.naturalWidth, h = img.naturalHeight
    c.width = Math.max(1, Math.round(r.w * w)); c.height = Math.max(1, Math.round(r.h * h))
    c.getContext('2d')!.drawImage(img, r.x * w, r.y * h, c.width, c.height, 0, 0, c.width, c.height)
    c.toBlob((b) => { if (b) void b.arrayBuffer().then((x) => invoke<Attachment[]>('preview_cut', new Uint8Array(x))).then((l) => { put({ attachments: [...useApp.getState().attachments, ...l.filter((a) => !a.error)].slice(0, 10) }); draft(t('What does this show?')); toast(t('The part you marked is attached. Ask anything about it.'), 'ok') }).catch(fail) }, 'image/png')
    setCut(false)
  }
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape' && (mark || cut || find)) { e.preventDefault(); e.stopPropagation(); setMark(null); setCut(false); setFind(''); getSelection()?.removeAllRanges(); return }
    if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); e.stopPropagation(); document.getElementById('pv-find')?.focus() }
    if (e.ctrlKey && ['+', '=', '-', '0'].includes(e.key)) { e.preventDefault(); e.stopPropagation(); if (e.key === '0') setZoom(1); else zoomTo(e.key === '-' ? 1 / 1.2 : 1.2) }
    if (e.altKey && e.key === 'ArrowRight' && at < list.length - 1) { e.preventDefault(); setAt(at + 1) }
    if (e.altKey && e.key === 'ArrowLeft' && at > 0) { e.preventDefault(); setAt(at - 1) }
  }
  const p: Look | null = doc && { src, doc, find, zoom, turn, cut, onCut, room, go: jump, at: setNow }
  const pages = doc?.view === 'pages' ? doc.pages!.length : doc?.view === 'slides' ? doc.slides!.length : 0, drawn = doc && (doc.view === 'pages' || doc.view === 'image') && !plain
  const word = (n: number) => (n < 1 ? t('less than a minute') : t('about {n} minutes', { n: Math.round(n) }))
  const NAMES: Record<Fact['kind'], [string, string]> = { date: ['calendar', t('Dates')], money: ['chart', t('Amounts')], mail: ['chat', t('Addresses')], link: ['globe', t('Links')], phone: ['bell', t('Phone numbers')] }
  return (
    <dialog ref={dialog} className="dialog looking" aria-label={t('Preview of {name}', { name: list[at].name })} onCancel={(e) => { e.preventDefault(); onClose() }} onKeyDown={key} onMouseDown={(e) => e.target === dialog.current && onClose()}>
      <div className="panel f-main dialog-in">
        <header className="pv-head"><Icon name={doc?.view === 'image' ? 'palette' : doc?.view === 'table' ? 'grid' : doc?.view === 'media' ? 'speaker' : 'document'} size={22} /><div><h2 title={list[at].name}>{list[at].name}</h2><small>{doc && [doc.ending.toUpperCase(), bytes(doc.size, 0), doc.changed && when(doc.changed), pages > 0 && t('{n} pages', { n: pages })].filter(Boolean).join(' · ')}</small></div>
          <form className="search sm" role="search" onSubmit={(e) => { e.preventDefault(); next() }}><Icon name="search" size={15} /><input id="pv-find" value={find} onChange={(e) => setFind(e.target.value)} placeholder={t('Find in this file')} aria-label={t('Find in this file')} />{find.trim().length > 1 && <small>{hits}</small>}</form>
          {list.length > 1 && <><IconButton icon="chevronLeft" size={15} label={t('Previous file')} disabled={at === 0} onClick={() => setAt(at - 1)} /><small>{at + 1} / {list.length}</small><IconButton icon="chevronRight" size={15} label={t('Next file')} disabled={at === list.length - 1} onClick={() => setAt(at + 1)} /></>}
          <IconButton icon="close" size={16} label={t('Close')} onClick={onClose} /></header>
        {doc && <div className="pv-tools" role="toolbar" aria-label={t('Tools')}>
          <IconButton icon="zoomOut" size={17} label={t('Zoom out')} onClick={() => zoomTo(1 / 1.2)} /><button type="button" className="link" title={t('Normal size')} onClick={() => setZoom(1)}>{Math.round(zoom * 100)}%</button><IconButton icon="zoomIn" size={17} label={t('Zoom in')} onClick={() => zoomTo(1.2)} />
          {doc.view === 'image' && <IconButton icon="refresh" size={16} label={t('Turn')} onClick={() => setTurn((turn + 90) % 360)} />}
          {pages > 1 && !plain && <label className="pv-num"><IconButton icon="chevronUp" size={13} label={t('Previous page')} disabled={now === 0} onClick={() => { setJump(null); setTimeout(() => setJump(now - 1)) }} /><input inputMode="numeric" aria-label={t('Page')} value={now + 1} onChange={(e) => { const n = +e.target.value; if (n >= 1 && n <= pages) { setJump(null); setTimeout(() => setJump(n - 1)) } }} /> / {pages}<IconButton icon="chevronDown" size={13} label={t('Next page')} disabled={now >= pages - 1} onClick={() => { setJump(null); setTimeout(() => setJump(now + 1)) }} /></label>}
          <span className="grow" />
          {drawn && <button type="button" className={cx('pv-btn', cut && 'on')} aria-pressed={cut} title={t('Ask about a part')} data-tip={t('Draw a frame around a chart, a formula or anything else, and ask NEXUS about it.')} onClick={() => setCut(!cut)}><Icon name="scan" size={16} />{t('Ask about a part')}</button>}
          {doc.text && <button type="button" className={cx('pv-btn', speaking && 'on')} title={t('Read aloud')} onClick={() => { if (doc.view !== 'media' && !speaking) setPlain(true); read(doc.text!) }}><Icon name={speaking ? 'stop' : 'speaker'} size={16} />{speaking ? t('Stop') : t('Read aloud')}</button>}
          {doc.text && doc.view !== 'text' && doc.view !== 'media' && <button type="button" className={cx('pv-btn', plain && 'on')} aria-pressed={plain} title={t('Words only')} data-tip={t('Shows only the text of the file, in the way the AI model reads it.')} onClick={() => setPlain(!plain)}><Icon name="document" size={16} />{t('Words only')}</button>}
          {doc.here && <IconButton icon="external" size={16} label={t('Open in its own program')} onClick={() => void call('preview_outside', { source: src }).catch(fail)} />}
          <IconButton icon="info" size={17} className={cx(info && 'on')} aria-pressed={info} label={t('At a glance')} onClick={() => setInfo(!info)} />
        </div>}
        <div className={cx('pv-main', info && doc?.text && 'with')}>
          <div ref={body} className="pv-body" onPointerUp={choose} onKeyUp={(e) => e.shiftKey && choose()}>
            {bad && <p className="hint pad">{bad}</p>}{!doc && !bad && <div className="pv-wait"><span className="spinner" /></div>}
            {p && (plain && doc!.view !== 'text' ? <Text {...p} doc={{ ...doc!, view: 'text' }} spoken={spoken} /> : { image: () => <Picture {...p} />, pages: () => <Pages {...p} />, doc: () => <WordDoc {...p} />, slides: () => <Slides {...p} />, table: () => <Tables {...p} />, archive: () => <Archive {...p} />, media: () => <Media {...p} />, markdown: () => <Text {...p} spoken={spoken} />, code: () => <Text {...p} spoken={spoken} />, text: () => <Text {...p} spoken={spoken} /> }[doc!.view]())}
            {cut && <p className="pv-hint">{t('Draw a frame around what you want to know more about.')}</p>}
          </div>
          {info && doc?.text && found && <aside className="pv-info" aria-label={t('At a glance')}>
            <h3>{t('At a glance')}</h3><dl><div><dt>{t('Words')}</dt><dd>{found.words.toLocaleString()}{doc.truncated && '+'}</dd></div><div><dt>{t('Reading time')}</dt><dd>{word(found.words / 220)}</dd></div><div><dt>{t('Language')}</dt><dd>{new Intl.DisplayNames([document.documentElement.lang || 'en'], { type: 'language' }).of(lang)}</dd></div></dl>
            {!doc.here && doc.view !== 'image' && <p className="hint">{t('The file is no longer where it was. NEXUS shows what it read from it.')}</p>}
            {found.list.map((g) => <section key={g.kind}><h4><Icon name={NAMES[g.kind][0]} size={15} />{NAMES[g.kind][1]}</h4><ul>{g.items.slice(0, 8).map((x) => <li key={x}><button type="button" title={t('Show where it stands')} onClick={() => jumpTo(x)}>{x}</button></li>)}</ul></section>)}
            {found.often.length > 0 && <section><h4><Icon name="search" size={15} />{t('Often mentioned')}</h4><ul className="chips">{found.often.map((x) => <li key={x}><button type="button" onClick={() => jumpTo(x)}>{x}</button></li>)}</ul></section>}
            <section className="pv-ask"><h4><Icon name="chat" size={15} />{t('Ask NEXUS')}</h4>{([['Summarise this file in a few clear points.', 'Summary'], ['What are the most important facts, dates and numbers in this file?', 'Key facts'], ['What should I do next because of this file? Make a short list.', 'What to do'], ['Ask me five questions that test whether I have understood this file, one after the other.', 'Quiz me']] as const).map(([q, l]) => <button key={l} type="button" className="btn" onClick={() => draft(`${t(q)}`)}>{t(l)}</button>)}</section>
          </aside>}
        </div>
        {mark && <div className="pv-pop" role="toolbar" aria-label={t('Selected text')} style={{ left: mark.x, top: mark.y }}>
          {([['Explain', 'Explain this in simple words.'], ['Summarise', 'Summarise this briefly.'], ['Translate', 'Translate this. If it is in my language, translate it into English.']] as const).map(([l, q]) => <button key={l} type="button" onClick={() => ask(t(q), mark.text)}>{t(l)}</button>)}
          <button type="button" onClick={() => draft(`\n\n> ${mark.text.slice(0, 6000).replace(/\n+/g, '\n> ')}\n\n(${doc?.name})`)}>{t('Ask…')}</button>
          <button type="button" onClick={() => { read(mark.text); setMark(null) }}>{t('Read aloud')}</button><button type="button" onClick={() => { void navigator.clipboard.writeText(mark.text); setMark(null); toast(t('Copied')) }}>{t('Copy')}</button></div>}
      </div>
    </dialog>
  )
}
