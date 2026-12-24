import { useEffect, useRef, useState } from 'react'
import { modelLabel, size, tokens } from '../lib/format'
import { t } from '../lib/i18n'
import { call, toError } from '../lib/ipc'
import type { ModelInfo, Provider } from '../lib/types'
import { useApp } from '../store/app'
import { Icon } from './Icon'
import { cx } from './ui'

export const capText = (m: ModelInfo) => [m.caps.vision && t('images'), m.caps.tools && t('tools'), m.caps.reasoning && t('reasoning'), m.caps.context && t('{n} context', { n: tokens(m.caps.context) })].filter(Boolean).join(' · ')

export function useModels(open: boolean) {
  const [list, set] = useState<{ p: Provider; models?: ModelInfo[]; error?: string }[] | null>(null)
  const localOnly = useApp((s) => s.settings.localOnly)
  useEffect(() => {
    if (!open) return
    let gone = false
    void call<Provider[]>('providers_list').then((ps) => {
      const use = ps.filter((p) => (p.local || !localOnly) && (!p.needsKey || p.key))
      if (gone) return
      set(use.map((p) => ({ p })))
      use.forEach((p) => {
        const put = (x: object) => !gone && set((l) => l?.map((e) => (e.p.id === p.id ? { ...e, ...x } : e)) ?? null)
        void call<ModelInfo[]>('provider_models', { id: p.id }).then((models) => put({ models })).catch((e) => put({ error: toError(e).message }))
      })
    })
    return () => { gone = true }
  }, [open, localOnly])
  return list
}

export function ModelPicker() {
  const { ai, pick, go } = useApp()
  const [open, set] = useState(false)
  const [q, setQ] = useState('')
  const list = useModels(open)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    const away = (e: MouseEvent) => !box.current?.contains(e.target as Node) && set(false)
    document.addEventListener('mousedown', away)
    return () => document.removeEventListener('mousedown', away)
  }, [open])
  useEffect(() => { const h = () => set(true); window.addEventListener('nexus-models', h); return () => window.removeEventListener('nexus-models', h) }, [])
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { set(false); box.current?.querySelector('button')?.focus() }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    e.preventDefault()
    const all = [...box.current!.querySelectorAll<HTMLElement>('input,[role=option]')]
    const i = all.indexOf(document.activeElement as HTMLElement)
    all[(i + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length]?.focus()
  }
  return (
    <div ref={box} className="picker" onKeyDown={open ? key : undefined}>
      <button type="button" className="pill big model" aria-haspopup="listbox" aria-expanded={open} title={t('Change model')} data-cmd="models" data-tip={t('Shows all models of your providers and of this computer.')} onClick={() => set(!open)}>
        {ai.model ? modelLabel(ai.model) : t('CHOOSE MODEL')}
      </button>
      {open && (
        <div className="picker-pop panel f-main">
          <div className="search sm"><Icon name="search" size={15} /><input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('Find a model')} aria-label={t('Find a model')} /></div>
          <div className="picker-list" role="listbox" aria-label={t('Models')}>
            {!list && <div className="skeleton" />}
            {list?.map(({ p, models, error }) => (
              <div key={p.id} role="group" aria-label={p.name}>
                <h3>{p.name}<small>{p.local ? t('on this computer') : t('online')}</small></h3>
                {!models && !error && <div className="skeleton sm" />}
                {error && <p className="err">{error}</p>}
                {models?.filter((m) => m.name.toLowerCase().includes(q.toLowerCase())).map((m) => (
                  <button key={m.id} type="button" role="option" aria-selected={ai.provider === p.id && ai.model === m.id} className={cx(ai.provider === p.id && ai.model === m.id && 'on')} onClick={() => { set(false); void pick(p.id, m.id) }}>
                    <b>{m.name}{p.local && !m.local && <i className="tag orange">{t('ONLINE')}</i>}</b><small>{[m.size ? size(m.size) : '', capText(m)].filter(Boolean).join(' · ')}</small>
                  </button>
                ))}
              </div>
            ))}
            {list?.length === 0 && <p>{t('No provider is ready yet.')}</p>}
          </div>
          <button type="button" className="link" onClick={() => go('settings', 'local')}>{t('Manage models')}</button>
        </div>
      )}
    </div>
  )
}
