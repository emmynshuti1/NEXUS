import type { Element, Root, RootContent } from 'hast'
import { createContext, memo, useContext, useRef, useState, type ComponentPropsWithoutRef } from 'react'
import ReactMarkdown from 'react-markdown'
import rehypeHighlight from 'rehype-highlight'
import remarkGfm from 'remark-gfm'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import { useApp } from '../store/app'
import { Icon } from './Icon'

const level = (n: RootContent) => (n.type === 'element' && /^h[1-6]$/.test(n.tagName) ? +n.tagName[1] : 0)

/** Groups everything from the first main heading into a card with one section per heading, as in the design. */
export function sections() {
  return (tree: Root) => {
    const start = tree.children.findIndex((n) => level(n) > 0 && level(n) <= 3)
    if (start < 0) return
    const out: Element[] = []
    let cur: Element | null = null
    for (const n of tree.children.slice(start)) {
      const l = level(n)
      if (!cur || l > 0) {
        cur = { type: 'element', tagName: 'section', properties: { className: [l > 3 ? 'md-sub' : 'md-sec'] }, children: [] }
        out.push(cur)
      }
      cur.children.push(n as Element)
    }
    tree.children = [...tree.children.slice(0, start), { type: 'element', tagName: 'div', properties: { className: ['md-card'] }, children: out }]
  }
}

function Code({ children, ...p }: ComponentPropsWithoutRef<'pre'>) {
  const ref = useRef<HTMLPreElement>(null)
  const [done, set] = useState(false)
  const lang = /language-([\w-]+)/.exec(((children as { props?: { className?: string } })?.props?.className) ?? '')?.[1]
  const copy = async () => {
    await navigator.clipboard.writeText(ref.current?.innerText ?? '')
    set(true)
    setTimeout(() => set(false), 1600)
  }
  return (
    <div className="code">
      <div className="code-head"><span>{lang ?? t('code')}</span><button type="button" onClick={() => void copy()}><Icon name={done ? 'check' : 'copy'} size={13} />{done ? t('Copied') : t('Copy')}</button></div>
      <pre ref={ref} tabIndex={0} {...p}>{children}</pre>
    </div>
  )
}

/** A mark such as [report.pdf, p. 3] becomes a button that opens the file at this page. */
export const cited = (text: string) => text.replace(/\[([^[\]\n]{1,140}\.\w{2,5}),? (?:pp?\.|pages?|slides?) ?(\d{1,4})(?:[-–, ]+\d+)*\](?!\()/gi, (_, name: string, page: string) => `[${name}, ${t('p. {n}', { n: page })}](#file/${page}/${encodeURIComponent(name)})`)
/** Inside the preview, a mark goes to the page of the file that is already open. */
export const CiteHere = createContext<((name: string, page: number) => boolean) | null>(null)
function openCited(href: string, here: ((name: string, page: number) => boolean) | null) {
  const [, page, name] = /^#file\/(\d+)\/(.+)$/.exec(href) ?? [], { messages, open, toast } = useApp.getState(), want = decodeURIComponent(name ?? '').trim().toLowerCase()
  if (here?.(want, +page)) return
  for (const m of [...messages].reverse()) {
    const index = m.attachments.findIndex((a) => a.name.toLowerCase() === want || a.name.replace(/[[\]]/g, '').toLowerCase() === want)
    if (index >= 0) return open({ kind: 'preview', list: m.attachments.map((x, n) => ({ source: { message: m.id, index: n }, name: x.name })), index, page: +page })
  }
  toast(t('That file is not attached to this conversation.'))
}

/** Raw HTML is never rendered, images are not fetched, and links open in the browser only after the core has checked them. */
export const Markdown = memo(function Markdown({ text }: { text: string }) {
  const here = useContext(CiteHere)
  return (
    <div className="md">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[[rehypeHighlight, { detect: false, ignoreMissing: true }], sections]}
        components={{
          a: ({ href, children }) => href?.startsWith('#file/') ? <button type="button" className="cite" title={t('Show this page')} onClick={() => openCited(href, here)}><Icon name="document" size={12} />{children}</button> : <a href={href} title={href} onClick={(e) => { e.preventDefault(); if (href) void call('link_open', { url: href }).catch(useApp.getState().fail) }}>{children}</a>,
          img: ({ alt }) => <span className="md-img"><Icon name="palette" size={14} />{alt || t('image')}</span>,
          pre: ({ node: _, ...p }) => <Code {...p} />,
          table: ({ node: _, ...p }) => <div className="md-table" tabIndex={0}><table {...p} /></div>,
          h1: ({ children }) => <h3><Icon name="document" size={23} stroke={2} />{children}</h3>,
          h2: ({ children }) => <h3><Icon name="document" size={23} stroke={2} />{children}</h3>,
          h3: ({ children }) => <h3><Icon name="document" size={23} stroke={2} />{children}</h3>,
          h4: ({ children }) => <h4><Icon name="checkbox" size={16} />{children}</h4>,
          input: ({ checked }) => <span className="md-check" role="img" aria-label={checked ? t('done') : t('not done')}><Icon name={checked ? 'checkbox' : 'square'} size={16} /></span>,
        }}
      >
        {cited(text)}
      </ReactMarkdown>
    </div>
  )
})
