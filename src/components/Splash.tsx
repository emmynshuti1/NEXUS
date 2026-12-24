import { useEffect, useRef, useState } from 'react'
import { t } from '../lib/i18n'
import { useApp } from '../store/app'
import { cx } from './ui'

const LEAST = 1500
/** The opening screen. It covers real work: reading settings, history and the state of the AI. A click or key skips it. */
export function Splash({ done }: { done: () => void }) {
  const { stage, version, settings, ready } = useApp()
  const [out, setOut] = useState(false)
  const start = useRef(performance.now())
  const still = document.documentElement.dataset.motion === 'off'
  useEffect(() => {
    if (!ready) return
    const h = setTimeout(() => setOut(true), Math.max(0, (still ? 500 : LEAST) - (performance.now() - start.current)))
    const skip = () => setOut(true)
    window.addEventListener('keydown', skip)
    window.addEventListener('pointerdown', skip)
    return () => { clearTimeout(h); window.removeEventListener('keydown', skip); window.removeEventListener('pointerdown', skip) }
  }, [ready, still])
  useEffect(() => { if (!out) return; const h = setTimeout(done, still ? 0 : 420); return () => clearTimeout(h) }, [out, still, done])
  const text = [t('Starting'), t('Loading your workspace'), t('Connecting to your AI'), settings.userName ? t('Welcome back, {name}', { name: settings.userName }) : t('Ready')][stage]
  return (
    <div className={cx('splash', out && 'out')} role="status" aria-label={t('NEXUS is starting')}>
      <svg className="sp-rings" viewBox="0 0 320 320" aria-hidden="true">
        <circle className="r1" cx="160" cy="160" r="150" pathLength="360" /><circle className="r2" cx="160" cy="160" r="128" pathLength="360" /><circle className="r3" cx="160" cy="160" r="104" pathLength="360" /><circle className="r4" cx="160" cy="160" r="82" pathLength="360" />
        <circle className="glow" cx="160" cy="160" r="70" /><circle className="core" cx="160" cy="160" r="30" /><circle className="dot" cx="160" cy="160" r="9" />
      </svg>
      <div className="sp-word" aria-hidden="true">{[...'NEXUS'].map((c, i) => <span key={i} style={{ animationDelay: `${0.18 + i * 0.09}s` }}>{c}</span>)}</div>
      <div className="sp-tag" aria-hidden="true">DIGITAL COMMAND CENTER</div>
      <div className="sp-bar" aria-hidden="true"><i style={{ transform: `scaleX(${[0.12, 0.45, 0.78, 1][stage]})` }} /></div>
      <p>{text}</p><small>{version && `v${version}`}</small>
    </div>
  )
}
