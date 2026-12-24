import { useEffect, useRef, useState } from 'react'
import { t } from '../lib/i18n'
import { call } from '../lib/ipc'
import { useApp } from '../store/app'
import { Icon } from './Icon'
import { Button, cx, Dialog } from './ui'

/** The user, everywhere: their picture if they chose one, otherwise the drawn figure. */
export function Person({ size, icon }: { size: number; icon?: number }) {
  const avatar = useApp((s) => s.avatar)
  return avatar ? <img className="person" src={avatar} width={size} height={size} alt="" draggable={false} /> : <Icon name="user" size={icon ?? size * 0.7} />
}

export async function choosePicture() {
  const { open, fail } = useApp.getState()
  try {
    const src = await call<string | null>('avatar_choose')
    if (src) open({ kind: 'picture', src })
  } catch (e) { fail(e) }
}

const VIEW = 260, OUT = 320
/** Move and enlarge the picture under a round window. The result is a small square, never the original file. */
export function PictureDialog({ src, onClose }: { src: string; onClose: () => void }) {
  const { fail, toast } = useApp()
  const [img, setImg] = useState<HTMLImageElement | null>(null)
  const [bad, setBad] = useState(false)
  const [zoom, setZoom] = useState(1)
  const [pos, setPos] = useState({ x: 0, y: 0 })
  const drag = useRef<{ x: number; y: number; px: number; py: number } | null>(null)
  useEffect(() => { const i = new Image(); i.onload = () => setImg(i); i.onerror = () => setBad(true); i.src = src }, [src])
  const base = img ? VIEW / Math.min(img.naturalWidth, img.naturalHeight) : 1
  const w = (img?.naturalWidth ?? 0) * base * zoom, h = (img?.naturalHeight ?? 0) * base * zoom
  // The window is always filled, whatever the user drags.
  const fit = (p: { x: number; y: number }, ww = w, hh = h) => ({ x: Math.max(-(ww - VIEW) / 2, Math.min((ww - VIEW) / 2, p.x)), y: Math.max(-(hh - VIEW) / 2, Math.min((hh - VIEW) / 2, p.y)) })
  const scale = (z: number) => { const v = Math.max(1, Math.min(5, z)); setZoom(v); setPos(fit({ x: (pos.x * v) / zoom, y: (pos.y * v) / zoom }, (w * v) / zoom, (h * v) / zoom)) }
  const save = async () => {
    const c = document.createElement('canvas')
    c.width = c.height = OUT
    const g = c.getContext('2d')!, k = OUT / VIEW
    g.imageSmoothingQuality = 'high'
    g.drawImage(img!, (VIEW / 2 - w / 2 + pos.x) * k, (VIEW / 2 - h / 2 + pos.y) * k, w * k, h * k)
    try { await call('avatar_set', { data: c.toDataURL('image/webp', 0.9) }); toast(t('Your picture was changed.'), 'ok'); onClose() } catch (e) { fail(e) }
  }
  const key = (e: React.KeyboardEvent) => { const d = { ArrowLeft: [-8, 0], ArrowRight: [8, 0], ArrowUp: [0, -8], ArrowDown: [0, 8] }[e.key]; if (d) { e.preventDefault(); setPos(fit({ x: pos.x + d[0], y: pos.y + d[1] })) } }
  return (
    <Dialog title={t('Place your picture')} onClose={onClose} footer={<><Button onClick={onClose}>{t('Cancel')}</Button><Button tone="primary" disabled={!img} onClick={() => void save()}>{t('Use this picture')}</Button></>}>
      {bad ? <p className="err">{t('That picture cannot be displayed.')}</p> : <div className="crop">
        <div className="crop-view" style={{ width: VIEW, height: VIEW }} role="application" tabIndex={0} aria-label={t('Picture. Drag it, or use the arrow keys.')} onKeyDown={key} onWheel={(e) => scale(zoom * (e.deltaY < 0 ? 1.08 : 0.93))}
          onPointerDown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); drag.current = { x: e.clientX, y: e.clientY, px: pos.x, py: pos.y } }} onPointerMove={(e) => { const d = drag.current; if (d) setPos(fit({ x: d.px + e.clientX - d.x, y: d.py + e.clientY - d.y })) }} onPointerUp={() => { drag.current = null }}>
          {img && <img src={src} alt="" draggable={false} style={{ width: w, height: h, transform: `translate(${VIEW / 2 - w / 2 + pos.x}px, ${VIEW / 2 - h / 2 + pos.y}px)` }} />}
        </div>
        <label className="crop-zoom"><Icon name="zoomOut" size={18} /><input type="range" min={1} max={5} step={0.05} value={zoom} aria-label={t('Size of the picture')} onChange={(e) => scale(+e.target.value)} /><Icon name="zoomIn" size={18} /></label>
        <p className="hint">{t('The picture stays on this computer.')}</p>
      </div>}
    </Dialog>
  )
}

/** Picture and name together, as in the settings and the guide. */
export function ProfileEditor() {
  const { avatar, settings, save, fail } = useApp()
  const [name, setName] = useState(settings.userName)
  useEffect(() => setName(settings.userName), [settings.userName])
  // Saved while typing, so every place that shows the name follows at once.
  useEffect(() => { if (name === settings.userName) return; const h = setTimeout(() => void save({ userName: name }), 350); return () => clearTimeout(h) }, [name, settings.userName, save])
  return (
    <div className="profile">
      <button type="button" className={cx('profile-pic', !avatar && 'none')} aria-label={avatar ? t('Change picture') : t('Add a picture')} onClick={() => void choosePicture()}><Person size={84} icon={46} /><span aria-hidden="true"><Icon name="camera" size={18} /></span></button>
      <div className="profile-tx">
        <label>{t('Your name')}<input value={name} maxLength={40} placeholder={t('Optional')} onChange={(e) => setName(e.target.value)} onBlur={() => name !== settings.userName && void save({ userName: name })} /></label>
        <div className="bar-row"><Button icon="camera" onClick={() => void choosePicture()}>{avatar ? t('Change picture') : t('Add a picture')}</Button>{avatar && <Button icon="trash" onClick={() => void call('avatar_set', { data: '' }).catch(fail)}>{t('Remove')}</Button>}</div>
        <small className="hint">{t('Your name and picture appear in conversations and at the top. The name is also told to the active model.')}</small>
      </div>
    </div>
  )
}
