import { invoke } from '@tauri-apps/api/core'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { facts, pageStart, places, type Fact, type Place } from '../lib/facts'
import { bytes, when } from '../lib/format'
import { t } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import type { Attachment } from '../lib/types'
import { detectLanguage, speakPart, stopSpeaking, useVoiceState } from '../lib/voice'
import { addFiles, useApp } from '../store/app'
import { Icon } from './Icon'
import { CiteHere, Markdown } from './Markdown'
import { Archive, Media, Pages, pageWidth, Picture, Slides, Tables, Text, Thumb, WordDoc, type Doc, type Look, type Source } from './PreviewViews'
import { cx, IconButton } from './ui'

/** What this window remembers: how wide its columns are, whether it fills the window, and where each file was left. */
interface Kept { left?: number; right?: number; full?: boolean; read?: [string, number][] }
const kept = (): Kept => { try { return (JSON.parse(localStorage.getItem('nexus-preview') ?? '{}') as Kept) ?? {} } catch { return {} } }
const keep = (x: Partial<Kept>) => { try { localStorage.setItem('nexus-preview', JSON.stringify({ ...kept(), ...x })) } catch { /* not important */ } }
const keyOf = (d: Doc) => `${d.name}|${d.size}`
const leftAt = (d: Doc) => kept().read?.find((x) => x[0] === keyOf(d))?.[1] ?? 0
const leave = (d: Doc, page: number) => keep({ read: [[keyOf(d), page] as [string, number], ...(kept().read ?? []).filter((x) => x[0] !== keyOf(d))].filter((x) => x[1] > 0).slice(0, 80) })

/** The number of the page. It can be emptied and written anew. Enter goes there at once, a pause does so as well. */
function PageBox({ now, count, go }: { now: number; count: number; go: (n: number) => void }) {
  const [typed, set] = useState<string | null>(null), h = useRef(0)
  useEffect(() => () => clearTimeout(h.current), [])
  const to = (x: string | null) => { clearTimeout(h.current); const n = parseInt(x ?? '', 10); if (n >= 1) go(Math.min(count, n) - 1) }
  return <div className="pv-num"><IconButton icon="chevronUp" size={13} label={t('Previous page')} disabled={now === 0} onClick={() => go(now - 1)} />
    <input inputMode="numeric" aria-label={t('Page')} title={t('Type a page number')} value={typed ?? String(now + 1)} style={{ width: `${Math.max(3, String(count).length + 2)}ch` }} onFocus={(e) => e.target.select()}
      onChange={(e) => { const x = e.target.value.replace(/\D/g, '').slice(0, 6); set(x); clearTimeout(h.current); if (x) h.current = window.setTimeout(() => to(x), 900) }}
      onBlur={() => { to(typed); set(null) }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') { e.preventDefault(); to(typed); set(null); const el = e.currentTarget; setTimeout(() => el.select(), 0) }
        if (e.key === 'Escape' && typed != null) { e.preventDefault(); e.stopPropagation(); clearTimeout(h.current); set(null) }
        if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); set(null); go(Math.min(count - 1, Math.max(0, now + (e.key === 'ArrowUp' ? -1 : 1)))) }
      }} /><span>/ {count}</span>
    <IconButton icon="chevronDown" size={13} label={t('Next page')} disabled={now >= count - 1} onClick={() => go(now + 1)} /></div>
}

/** The edge between two columns. */
function Split({ side, set }: { side: 'left' | 'right'; set: (w: number) => void }) {
  const move = (e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0) return
    e.preventDefault()
    const el = e.currentTarget, box = el.parentElement!.getBoundingClientRect()
    let w = 0
    el.setPointerCapture(e.pointerId)
    const go = (p: PointerEvent) => { w = Math.round(Math.max(side === 'left' ? 130 : 230, Math.min(box.width * 0.42, side === 'left' ? p.clientX - box.left : box.right - p.clientX))); set(w) }
    const up = () => { el.removeEventListener('pointermove', go); el.removeEventListener('pointerup', up); if (w) keep({ [side]: w }) }
    el.addEventListener('pointermove', go)
    el.addEventListener('pointerup', up)
  }
  return <span className={cx('pv-split', side)} aria-hidden="true" title={t('Drag to change the size')} onPointerDown={move} />
}

/** Questions about the file, answered beside it. They belong to the open conversation like any others. */
function AskHere({ since, quote, clear, ask, cite }: { since: number; quote: string; clear: () => void; ask: (q: string) => Promise<boolean>; cite: (name: string, page: number) => boolean }) {
  const { messages, busy, active, attachments } = useApp(), [text, set] = useState(''), running = active != null && busy.has(active)
  const mine = messages.filter((m) => m.id > since), end = useRef<HTMLDivElement>(null), last = mine.at(-1)
  useEffect(() => { end.current?.scrollIntoView({ block: 'nearest' }) }, [mine.length, last?.content.length])
  const go = (q: string) => { if (running || !q.trim()) return; void ask(q.trim()).then((ok) => ok && set('')) }
  const cutOut = attachments.filter((a) => a.kind === 'image' && a.name.startsWith('Part '))
  return <>
    <div className="pv-talk" role="log" aria-label={t('Conversation')}>
      {!mine.length && <><p className="hint">{t('Ask anything about this file. The answer appears here, with marks that lead to the page.')}</p><div className="pv-ask">{([['Summarise this file in a few clear points.', 'Summary'], ['What are the most important facts, dates and numbers in this file?', 'Key facts'], ['What should I do next because of this file? Make a short list.', 'What to do'], ['Ask me five questions that test whether I have understood this file, one after the other.', 'Quiz me']] as const).map(([q, l]) => <button key={l} type="button" className="btn" disabled={running} onClick={() => go(t(q))}>{t(l)}</button>)}</div></>}
      <CiteHere.Provider value={cite}>{mine.map((m) => m.role === 'user' ? <p key={m.id} className="pv-me">{m.content.split('\n\n> ')[0].slice(0, 400)}</p> : <div key={m.id} className="pv-it">{m.content ? <Markdown text={m.content} /> : m.error ? <p className="err">{(JSON.parse(m.error) as { message: string }).message}</p> : <span className="typing"><i /><i /><i /></span>}</div>)}</CiteHere.Provider>
      <div ref={end} />
    </div>
    <form className="pv-field" onSubmit={(e) => { e.preventDefault(); go(text) }}>
      {(quote || cutOut.length > 0) && <p className="pv-quote"><Icon name={quote ? 'chat' : 'scan'} size={13} /><span>{quote || t('The part you marked')}</span><IconButton icon="close" size={10} label={t('Remove')} onClick={() => { clear(); if (!quote) useApp.setState({ attachments: attachments.filter((a) => !cutOut.includes(a)) }) }} /></p>}
      <textarea id="pv-question" rows={2} value={text} onChange={(e) => set(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); go(text) } }} placeholder={quote || cutOut.length ? t('What do you want to know about it?') : t('Ask about this file…')} aria-label={t('Ask about this file…')} />
      {running ? <IconButton icon="stop" size={15} label={t('Stop generating')} onClick={() => void call('chat_cancel', { conversation: active })} /> : <IconButton icon="send" size={17} type="submit" label={t('Send')} disabled={!text.trim()} />}
    </form>
  </>
}

/** Looks at an attached file without leaving NEXUS: its pages, tables, pictures, sound and words, and asks about any part of it. */
export function Preview({ list, index, page, onClose }: { list: { source: Source; name: string }[]; index: number; page?: number; onClose: () => void }) {
  const { fail, set: put, toast } = useApp()
  /** Files that were sent while this window was open are found in their message from then on. */
  const [sent, setSent] = useState<Record<number, Source>>({})
  const [at, setAt] = useState(index), src = sent[at] ?? list[at].source
  const [doc, setDoc] = useState<Doc | null>(null), [bad, setBad] = useState(''), [find, setFind] = useState(''), [zoom, setZoom] = useState(1), [turn, setTurn] = useState(0), [cut, setCut] = useState(false), [now, setNow] = useState(0), [plain, setPlain] = useState(false), [resumed, setResumed] = useState(0)
  const [left, setLeft] = useState<'' | 'pages' | 'contents' | 'results'>(''), [right, setRight] = useState<'' | 'info' | 'ask'>(() => (document.documentElement.classList.contains('w960') ? '' : 'info')), [wide, setWide] = useState(() => ({ left: 178, right: 300, ...kept() })), [full, setFull] = useState(() => !!kept().full)
  const [mark, setMark] = useState<{ text: string; x: number; y: number } | null>(null), [quote, setQuote] = useState(''), [spoken, setSpoken] = useState<number | null>(null), [hit, setHit] = useState(-1), [heads, setHeads] = useState<{ text: string; level: number }[]>([])
  const [since] = useState(() => useApp.getState().messages.reduce((n, m) => Math.max(n, m.id), 0))
  const dialog = useRef<HTMLDialogElement>(null), body = useRef<HTMLDivElement>(null), [room, setRoom] = useState(900), speaking = useVoiceState((s) => s.speaking)
  /** After a jump the page is known. Scrolling that the jump causes says nothing about it. */
  const steady = useRef(0), anchor = useRef<{ n: number; part: number } | null>(null), chase = useRef(0), nowAt = useRef(0)
  const scroller = () => body.current?.querySelector<HTMLElement>('.pv-scroll') ?? null
  const paged = doc != null && !plain && (doc.view === 'pages' || doc.view === 'slides'), pages = doc?.view === 'pages' ? doc.pages!.length : doc?.view === 'slides' ? doc.slides!.length : 0
  const seeing = useCallback((n: number) => { nowAt.current = n; setNow(n) }, [])

  useEffect(() => { const d = dialog.current!, back = document.activeElement as HTMLElement | null; if (!d.open) d.showModal(); return () => { stopSpeaking(); d.close(); back?.focus?.() } }, [])
  useEffect(() => { const o = new ResizeObserver(([e]) => setRoom(e.contentRect.width)); if (body.current) o.observe(body.current); return () => o.disconnect() }, [doc])
  useEffect(() => {
    let on = true
    setDoc(null); setBad(''); setFind(''); setZoom(1); setTurn(0); setCut(false); seeing(0); setPlain(false); setMark(null); setQuote(''); setSpoken(null); setHit(-1); setHeads([]); setResumed(0); stopSpeaking()
    anchor.current = null
    call<Doc>('preview_open', { source: src }).then((d) => {
      if (!on) return
      const n = d.view === 'pages' ? d.pages!.length : d.view === 'slides' ? d.slides!.length : 0, asked = at === index && page ? page - 1 : 0, old = asked ? 0 : leftAt(d), to = Math.min(n - 1, asked || old)
      setDoc(d)
      setLeft(n > 1 && innerWidth > 1100 ? 'pages' : '')
      if (n > 1 && to > 0) { seeing(to); if (old) setResumed(to + 1); requestAnimationFrame(() => goTo(to)) }
      setTimeout(() => scroller()?.focus({ preventScroll: true }), 60)
    }).catch((e) => on && setBad(toError(e).message))
    return () => { on = false }
  }, [at]) // eslint-disable-line react-hooks/exhaustive-deps
  // The next opening continues where this one ended.
  useEffect(() => { if (!doc || !pages) return; const h = setTimeout(() => leave(doc, now), 600); return () => clearTimeout(h) }, [doc, now, pages])

  // ---------- which page is seen, and staying there while sizes change
  const goTo = useCallback((n: number) => {
    const box = scroller(), el = box?.querySelector<HTMLElement>(`[data-page="${n}"]`)
    if (!box || !el) return
    steady.current = performance.now() + 250
    box.scrollTop += el.getBoundingClientRect().top - box.getBoundingClientRect().top - 12
    anchor.current = { n, part: 0 }
    seeing(n)
  }, [seeing])
  useEffect(() => {
    const root = body.current
    if (!root || !doc) return
    const look = (e: Event) => {
      const box = e.target as HTMLElement
      setMark(null)
      if (!box.classList?.contains('pv-scroll') || performance.now() < steady.current) return
      const line = box.getBoundingClientRect().top + box.clientHeight * 0.4
      let best: HTMLElement | null = null
      for (const el of box.querySelectorAll<HTMLElement>('[data-page]')) { if (el.getBoundingClientRect().top > line) break; best = el }
      if (!best) { anchor.current = { n: -1, part: box.scrollTop / (box.scrollHeight || 1) }; return }
      const r = best.getBoundingClientRect(), n = +best.dataset.page!, end = box.scrollTop + box.clientHeight >= box.scrollHeight - 3
      anchor.current = { n, part: (line - r.top) / (r.height || 1) }
      // At the very end the last page counts, even when it is too short to reach the middle.
      if (end) seeing([...box.querySelectorAll('[data-page]')].length - 1)
      else seeing(n)
    }
    // From the moment on in which the user scrolls, every movement counts again.
    const hand = () => { steady.current = 0 }
    root.addEventListener('scroll', look, true)
    root.addEventListener('wheel', hand, { passive: true })
    root.addEventListener('pointerdown', hand)
    return () => { root.removeEventListener('scroll', look, true); root.removeEventListener('wheel', hand); root.removeEventListener('pointerdown', hand) }
  }, [doc, seeing])
  useLayoutEffect(() => {
    const a = anchor.current, box = scroller()
    if (!a || !box) return
    steady.current = performance.now() + 250
    if (a.n < 0) { box.scrollTop = a.part * box.scrollHeight; return }
    const el = box.querySelector<HTMLElement>(`[data-page="${a.n}"]`)
    if (!el) return
    const r = el.getBoundingClientRect(), top = box.getBoundingClientRect().top
    box.scrollTop += a.part ? r.top + a.part * r.height - top - box.clientHeight * 0.4 : r.top - top - 12
  }, [zoom, room, turn, plain])

  const zoomTo = (f: number) => setZoom((z) => Math.round(Math.min(5, Math.max(0.3, z * f)) * 100) / 100)
  /** The whole page, or as wide as there is room. */
  const wholePage = () => { const box = scroller(), s = doc?.pages?.[now]; if (!box || !s) return; const all = Math.round(((box.clientHeight - 48) * (s[0] / s[1]) / pageWidth(room)) * 100) / 100; setZoom((z) => (Math.abs(z - all) < 0.02 ? 1 : Math.max(0.2, all))) }
  useEffect(() => { const el = body.current; if (!el) return; const h = (e: WheelEvent) => { if (!e.ctrlKey) return; e.preventDefault(); e.stopPropagation(); zoomTo(e.deltaY < 0 ? 1.12 : 1 / 1.12) }; el.addEventListener('wheel', h, { passive: false }); return () => el.removeEventListener('wheel', h) }, [doc])

  // ---------- finding: all places in the file, not only those that are drawn already
  const inside = doc != null && !['table', 'archive', 'image'].includes(doc.view)
  const found = useMemo(() => (doc?.text ? facts(doc.text) : null), [doc]), lang = useMemo(() => (doc?.text ? detectLanguage(doc.text.slice(0, 6000), document.documentElement.lang || 'en').lang : 'en'), [doc])
  const hits = useMemo((): Place[] => (doc?.text && inside ? places(doc.text, find) : []), [doc, find, inside])
  const show = (k: number, all = hits) => {
    const h = all[k]
    if (!h) return
    setHit(k)
    clearTimeout(chase.current)
    const pageEl = paged && h.page ? h.page - 1 : -1
    if (pageEl >= 0) goTo(pageEl)
    // The words of a page may still be on their way.
    const end = Date.now() + 5000, seek = () => {
      const root = pageEl >= 0 ? scroller()?.querySelector(`[data-page="${pageEl}"]`) : body.current, list = [...(root?.querySelectorAll<HTMLElement>('mark, .hit.first') ?? [])], to = list[Math.min(pageEl >= 0 ? h.nth : k, list.length - 1)]
      if (!to) { if (Date.now() < end) chase.current = window.setTimeout(seek, 150); return }
      body.current?.querySelectorAll('.here').forEach((x) => x.classList.remove('here'))
      to.classList.add('here')
      steady.current = performance.now() + 250
      to.scrollIntoView({ block: 'center' })
      const box = scroller()
      if (box && pageEl >= 0) { const r = root!.getBoundingClientRect(); anchor.current = { n: pageEl, part: (box.getBoundingClientRect().top + box.clientHeight * 0.4 - r.top) / r.height }; seeing(pageEl) }
    }
    chase.current = window.setTimeout(seek, 40)
  }
  const step = (way: number) => { if (hits.length) show(hit < 0 ? (way > 0 ? Math.max(0, hits.findIndex((h) => !paged || h.page > nowAt.current)) : hits.length - 1) : (hit + way + hits.length) % hits.length) }
  const search = (q: string) => { setFind(q); setHit(-1); clearTimeout(chase.current); if (q.trim().length > 1 && inside) setLeft('results'); else setLeft((l) => (l === 'results' ? (pages > 1 ? 'pages' : '') : l)) }
  const jumpTo = (word: string) => { search(word); show(0, doc?.text ? places(doc.text, word) : []) }
  useEffect(() => () => clearTimeout(chase.current), [])

  // ---------- contents of documents without pages
  const HEADS = '.pv-paper h3, .pv-md :is(h3, h4)'
  useEffect(() => { if (!doc || !['doc', 'markdown'].includes(doc.view)) return; const h = setTimeout(() => { const list = [...(body.current?.querySelectorAll<HTMLElement>(HEADS) ?? [])].map((x) => ({ text: x.innerText.trim(), level: x.tagName === 'H4' ? 2 : +(x.dataset.l ?? 1) })).filter((x) => x.text); setHeads(list); if (list.length > 2 && innerWidth > 1100) setLeft((l) => l || 'contents') }, 120); return () => clearTimeout(h) }, [doc])

  // ---------- asking
  const ask = async (q: string, about = quote) => {
    const { attachments, draft, messages } = useApp.getState(), waiting = 'id' in src && attachments.some((a) => a.id === src.id), ids = attachments.map((a) => a.id)
    const text = about ? `${q}\n\n> ${about.slice(0, 6000).replace(/\n+/g, '\n> ')}\n\n(${doc?.name}${paged ? `, p. ${now + 1}` : ''})` : waiting || messages.at(-1)?.role === 'assistant' && useApp.getState().messages.some((m) => m.id > since) ? q : `${q} (${doc?.name})`
    setRight('ask')
    const ok = await useApp.getState().send(text)
    if (!ok) return false
    setQuote('')
    // What stood in the message field has nothing to do with this question.
    if (draft) put({ draft })
    const of = useApp.getState().messages.findLast((m) => m.role === 'user' && m.attachments.length)
    if (waiting && of) setSent(Object.fromEntries(list.flatMap((x, i) => { const n = 'id' in x.source ? ids.indexOf(x.source.id) : -1; return n >= 0 ? [[i, { message: of.id, index: n }]] : [] })))
    return true
  }
  const cite = (name: string, n: number) => { const i = list.findIndex((x) => x.name.toLowerCase() === name || x.name.replace(/[[\]]/g, '').toLowerCase() === name); if (i !== at || !pages || n > pages) return false; setPlain(false); requestAnimationFrame(() => goTo(n - 1)); return true }
  const wonder = (text: string) => { setQuote(text); setMark(null); setRight('ask'); setTimeout(() => document.getElementById('pv-question')?.focus(), 60) }
  const note = (text: string) => void call('item_save', { kind: 'notes', item: { id: 0, title: text.replace(/\s+/g, ' ').slice(0, 90), body: `${text}\n\n(${doc?.name}${paged ? `, ${t('p. {n}', { n: now + 1 })}` : ''})`, updatedAt: 0 } }).then(() => { setMark(null); toast(t('Saved to your notes.'), 'ok') }).catch(fail)
  const choose = () => setTimeout(() => { const s = getSelection(), text = s?.toString().replace(/[ \t]+/g, ' ').trim() ?? ''; if (!s || text.length < 2 || !body.current?.contains(s.anchorNode)) return setMark(null); const r = s.getRangeAt(0).getBoundingClientRect(), d = dialog.current!.getBoundingClientRect(); setMark({ text, x: Math.min(d.width - 290, Math.max(290, r.left + r.width / 2 - d.left)), y: Math.max(64, r.top - d.top - 8) }) }, 0)
  const read = (text: string, from = 0) => { if (speaking) { stopSpeaking(); return setSpoken(null) } void speakPart(text, (n) => setSpoken(from + n)).finally(() => setSpoken(null)) }
  /** From the page that is open, not always from the beginning. */
  const readOn = () => { const text = doc!.text!, from = paged && now > 0 ? pageStart(text, now + 1) : 0; if (doc!.view !== 'media' && !speaking) setPlain(true); read(text.slice(from), from) }
  const onCut = (r: { x: number; y: number; w: number; h: number }, img: HTMLImageElement) => {
    const c = document.createElement('canvas'), w = img.naturalWidth, h = img.naturalHeight
    c.width = Math.max(1, Math.round(r.w * w)); c.height = Math.max(1, Math.round(r.h * h))
    c.getContext('2d')!.drawImage(img, r.x * w, r.y * h, c.width, c.height, 0, 0, c.width, c.height)
    c.toBlob((b) => { if (b) void b.arrayBuffer().then((x) => invoke<Attachment[]>('preview_cut', new Uint8Array(x))).then((l) => { addFiles(l.filter((a) => !a.error)); setRight('ask'); setTimeout(() => document.getElementById('pv-question')?.focus(), 60) }).catch(fail) }, 'image/png')
    setCut(false)
  }
  const key = (e: React.KeyboardEvent) => {
    const typing = (e.target as HTMLElement).matches('input,textarea')
    if (e.key === 'Escape' && (mark || cut || find)) { e.preventDefault(); e.stopPropagation(); setMark(null); setCut(false); search(''); getSelection()?.removeAllRanges(); return }
    if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); e.stopPropagation(); (document.getElementById('pv-find') as HTMLInputElement | null)?.select() }
    if (e.ctrlKey && e.key.toLowerCase() === 'g' && pages > 1) { e.preventDefault(); e.stopPropagation(); dialog.current?.querySelector<HTMLInputElement>('.pv-num input')?.focus() }
    if (e.ctrlKey && ['+', '=', '-', '0'].includes(e.key)) { e.preventDefault(); e.stopPropagation(); if (e.key === '0') setZoom(1); else zoomTo(e.key === '-' ? 1 / 1.2 : 1.2) }
    if (e.altKey && e.key === 'ArrowRight' && at < list.length - 1) { e.preventDefault(); setAt(at + 1) }
    if (e.altKey && e.key === 'ArrowLeft' && at > 0) { e.preventDefault(); setAt(at - 1) }
    if (typing || !paged || e.ctrlKey || e.altKey) return
    const to = { PageDown: now + 1, PageUp: now - 1, ArrowRight: now + 1, ArrowLeft: now - 1, Home: 0, End: pages - 1 }[e.key]
    if (to != null) { e.preventDefault(); goTo(Math.min(pages - 1, Math.max(0, to))) }
  }
  const p: Look | null = doc && { src, doc, find, zoom, turn, cut, onCut, room }
  const drawn = doc && (doc.view === 'pages' || doc.view === 'image') && !plain
  const word = (n: number) => (n < 1 ? t('less than a minute') : Math.round(n) === 1 ? t('about a minute') : t('about {n} minutes', { n: Math.round(n) }))
  const NAMES: Record<Fact['kind'], [string, string]> = { date: ['calendar', t('Dates')], money: ['chart', t('Amounts')], mail: ['chat', t('Addresses')], link: ['globe', t('Links')], phone: ['bell', t('Phone numbers')] }
  const tabs = ([[pages > 1, 'pages', t('Pages')], [heads.length > 1, 'contents', t('Contents')], [hits.length > 0 || left === 'results', 'results', t('Results')]] as const).filter((x) => x[0])
  const columns = [left && tabs.length ? `${wide.left}px` : '', 'minmax(0, 1fr)', right && doc ? `${wide.right}px` : ''].filter(Boolean).join(' ')
  return (
    <dialog ref={dialog} className={cx('dialog looking', full && 'full')} aria-label={t('Preview of {name}', { name: list[at].name })} onCancel={(e) => { e.preventDefault(); onClose() }} onKeyDown={key} onMouseDown={(e) => e.target === dialog.current && onClose()}>
      <div className="panel f-main dialog-in">
        <header className="pv-head"><Icon name={doc?.view === 'image' ? 'palette' : doc?.view === 'table' ? 'grid' : doc?.view === 'media' ? 'speaker' : 'document'} size={22} /><div><h2 title={list[at].name}>{list[at].name}</h2><small>{doc && [doc.ending.toUpperCase(), bytes(doc.size, 0), doc.changed && when(doc.changed), pages > 0 && t('{n} pages', { n: pages })].filter(Boolean).join(' · ')}</small></div>
          <form className="search sm" role="search" onSubmit={(e) => { e.preventDefault(); step(1) }}><Icon name="search" size={15} /><input id="pv-find" value={find} onChange={(e) => search(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && e.shiftKey) { e.preventDefault(); step(-1) } }} placeholder={t('Find in this file')} aria-label={t('Find in this file')} />{find.trim().length > 1 && inside && <small aria-live="polite">{hit < 0 ? hits.length : `${hit + 1}/${hits.length}`}</small>}</form>
          {inside && find.trim().length > 1 && <><IconButton icon="chevronUp" size={13} label={t('Previous place')} disabled={!hits.length} onClick={() => step(-1)} /><IconButton icon="chevronDown" size={13} label={t('Next place')} disabled={!hits.length} onClick={() => step(1)} /></>}
          {list.length > 1 && <><IconButton icon="chevronLeft" size={15} label={t('Previous file')} disabled={at === 0} onClick={() => setAt(at - 1)} /><small>{at + 1} / {list.length}</small><IconButton icon="chevronRight" size={15} label={t('Next file')} disabled={at === list.length - 1} onClick={() => setAt(at + 1)} /></>}
          <IconButton icon="expand" size={15} className={cx(full && 'on')} aria-pressed={full} label={full ? t('Smaller window') : t('Fill the window')} onClick={() => { keep({ full: !full }); setFull(!full) }} /><IconButton icon="close" size={16} label={t('Close')} onClick={onClose} /></header>
        {doc && <div className="pv-tools" role="toolbar" aria-label={t('Tools')}>
          {tabs.length > 0 && <IconButton icon="sidebar" size={17} className={cx(left && 'on')} aria-pressed={!!left} label={left ? t('Hide the overview') : t('Show the overview')} onClick={() => setLeft(left ? '' : tabs[0][1])} />}
          <IconButton icon="zoomOut" size={17} label={t('Zoom out')} onClick={() => zoomTo(1 / 1.2)} /><button type="button" className="link" title={t('Normal size')} onClick={() => setZoom(1)}>{Math.round(zoom * 100)}%</button><IconButton icon="zoomIn" size={17} label={t('Zoom in')} onClick={() => zoomTo(1.2)} />
          {doc.view === 'pages' && !plain && <IconButton icon="document" size={16} label={t('Whole page or full width')} onClick={wholePage} />}
          {drawn && <IconButton icon="refresh" size={16} label={t('Turn')} onClick={() => setTurn((turn + 90) % 360)} />}
          {pages > 1 && !plain && <PageBox now={now} count={pages} go={goTo} />}
          {resumed > 0 && now === resumed - 1 && !plain && <span className="pv-resumed" role="status">{t('Continued on page {n}.', { n: resumed })} <button type="button" className="link" onClick={() => { setResumed(0); goTo(0) }}>{t('From the beginning')}</button></span>}
          <span className="grow" />
          {drawn && <button type="button" className={cx('pv-btn', cut && 'on')} aria-pressed={cut} title={t('Ask about a part')} data-tip={t('Draw a frame around a chart, a formula or anything else, and ask NEXUS about it.')} onClick={() => setCut(!cut)}><Icon name="scan" size={16} />{t('Ask about a part')}</button>}
          {doc.text && <button type="button" className={cx('pv-btn', speaking && 'on')} title={t('Read aloud')} data-tip={t('Begins at the page that is open. The line that is spoken is marked.')} onClick={readOn}><Icon name={speaking ? 'stop' : 'speaker'} size={16} />{speaking ? t('Stop') : t('Read aloud')}</button>}
          {doc.text && doc.view !== 'text' && doc.view !== 'media' && <button type="button" className={cx('pv-btn', plain && 'on')} aria-pressed={plain} title={t('Words only')} data-tip={t('Shows only the text of the file, in the way the AI model reads it.')} onClick={() => setPlain(!plain)}><Icon name="document" size={16} />{t('Words only')}</button>}
          {doc.here && <IconButton icon="external" size={16} label={t('Open in its own program')} onClick={() => void call('preview_outside', { source: src }).catch(fail)} />}
          <button type="button" className={cx('pv-btn', right === 'ask' && 'on')} aria-pressed={right === 'ask'} title={t('Ask about this file')} onClick={() => { setRight(right === 'ask' ? '' : 'ask'); setTimeout(() => document.getElementById('pv-question')?.focus(), 60) }}><Icon name="chat" size={16} />{t('Ask')}</button>
          <IconButton icon="info" size={17} className={cx(right === 'info' && 'on')} aria-pressed={right === 'info'} label={t('At a glance')} onClick={() => setRight(right === 'info' ? '' : 'info')} />
        </div>}
        <div className={cx('pv-main', left && tabs.length > 0 && 'has-left', right && doc && 'has-right')} style={{ '--columns': columns, '--pl': `${wide.left}px`, '--pr': `${wide.right}px` } as React.CSSProperties}>
          {left && tabs.length > 0 && <nav className="pv-left" aria-label={t('Overview')}>
            {tabs.length > 1 && <div className="tabs" role="tablist" aria-label={t('Overview')}>{tabs.map(([, id, label]) => <button key={id} type="button" role="tab" aria-selected={left === id} onClick={() => setLeft(id)}>{label}</button>)}</div>}
            {left === 'pages' && doc?.view === 'pages' && <div className="pv-thumbs">{doc.pages!.map((s, i) => <Thumb key={`${at}.${i}`} src={src} n={i} size={s} on={i === now} pick={() => { setPlain(false); requestAnimationFrame(() => goTo(i)) }} />)}</div>}
            {left === 'pages' && doc?.view === 'slides' && <ol className="pv-heads">{doc.slides!.map((s, i) => <li key={i}><button type="button" className={cx(i === now && 'on')} aria-current={i === now ? 'page' : undefined} title={s.title} onClick={() => { setPlain(false); requestAnimationFrame(() => goTo(i)) }}><b>{i + 1}</b>{s.title || s.lines[0] || t('Slide {n}', { n: i + 1 })}</button></li>)}</ol>}
            {left === 'contents' && <ul className="pv-heads">{heads.map((h, i) => <li key={i} style={{ paddingLeft: `${(Math.min(4, h.level) - 1) * 12}px` }}><button type="button" title={h.text} onClick={() => body.current?.querySelectorAll(HEADS)[i]?.scrollIntoView({ block: 'start' })}>{h.text}</button></li>)}</ul>}
            {left === 'results' && (hits.length ? <ul className="pv-hits">{hits.map((h, i) => <li key={i}><button type="button" className={cx(i === hit && 'on')} aria-current={i === hit || undefined} onClick={() => show(i)}>{h.page > 0 && <small>{t('p. {n}', { n: h.page })}</small>}<span>{h.before}<mark>{h.hit}</mark>{h.after}</span></button></li>)}</ul> : <p className="hint pad">{find.trim().length > 1 ? t('Nothing found.') : t('Type what you are looking for.')}</p>)}
          </nav>}
          <div ref={body} className="pv-body" onPointerUp={choose} onKeyUp={(e) => e.shiftKey && choose()}>
            {bad && <p className="hint pad" role="alert">{bad}</p>}{!doc && !bad && <div className="pv-wait"><span className="spinner" /></div>}
            {p && (plain && doc!.view !== 'text' ? <Text {...p} doc={{ ...doc!, view: 'text' }} spoken={spoken} /> : { image: () => <Picture {...p} />, pages: () => <Pages {...p} />, doc: () => <WordDoc {...p} />, slides: () => <Slides {...p} />, table: () => <Tables {...p} />, archive: () => <Archive {...p} />, media: () => <Media {...p} />, markdown: () => <Text {...p} spoken={spoken} />, code: () => <Text {...p} spoken={spoken} />, text: () => <Text {...p} spoken={spoken} /> }[doc!.view]())}
            {cut && <p className="pv-hint">{t('Draw a frame around what you want to know more about.')}</p>}
          </div>
          {right === 'info' && doc && <aside className="pv-info" aria-label={t('At a glance')}>
            <h3>{t('At a glance')}</h3>{doc.text && found ? <dl><div><dt>{t('Words')}</dt><dd>{found.words.toLocaleString()}{doc.truncated && '+'}</dd></div><div><dt>{t('Reading time')}</dt><dd>{word(found.words / 220)}</dd></div><div><dt>{t('Language')}</dt><dd>{new Intl.DisplayNames([document.documentElement.lang || 'en'], { type: 'language' }).of(lang)}</dd></div></dl> : <p className="hint">{t('There are no words in this file. You can still ask about what it shows.')}</p>}
            {!doc.here && doc.view !== 'image' && <p className="hint">{t('The file is no longer where it was. NEXUS shows what it read from it.')}</p>}
            {found?.list.map((g) => <section key={g.kind}><h4><Icon name={NAMES[g.kind][0]} size={15} />{NAMES[g.kind][1]}</h4><ul>{g.items.slice(0, 8).map((x) => <li key={x}><button type="button" title={t('Show where it stands')} onClick={() => jumpTo(x)}>{x}</button></li>)}</ul></section>)}
            {found && found.often.length > 0 && <section><h4><Icon name="search" size={15} />{t('Often mentioned')}</h4><ul className="oft">{found.often.map((x) => <li key={x}><button type="button" onClick={() => jumpTo(x)}>{x}</button></li>)}</ul></section>}
          </aside>}
          {right === 'ask' && doc && <aside className="pv-info ask" aria-label={t('Ask about this file')}><AskHere since={since} quote={quote} clear={() => setQuote('')} ask={ask} cite={cite} /></aside>}
          {left && tabs.length > 0 && <Split side="left" set={(w) => setWide((x) => ({ ...x, left: w }))} />}{right && doc && <Split side="right" set={(w) => setWide((x) => ({ ...x, right: w }))} />}
        </div>
        {mark && <div className="pv-pop" role="toolbar" aria-label={t('Selected text')} style={{ left: mark.x, top: mark.y }}>
          {([['Explain', 'Explain this in simple words.'], ['Summarise', 'Summarise this briefly.'], ['Translate', 'Translate this. If it is in my language, translate it into English.']] as const).map(([l, q]) => <button key={l} type="button" onClick={() => { const text = mark.text; setMark(null); void ask(t(q), text) }}>{t(l)}</button>)}
          <button type="button" onClick={() => wonder(mark.text)}>{t('Ask…')}</button><button type="button" onClick={() => note(mark.text)}>{t('To my notes')}</button>
          <button type="button" onClick={() => { read(mark.text); setMark(null) }}>{t('Read aloud')}</button><button type="button" onClick={() => { void navigator.clipboard.writeText(mark.text); setMark(null); toast(t('Copied')) }}>{t('Copy')}</button></div>}
      </div>
    </dialog>
  )
}
