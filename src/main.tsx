import '@fontsource/dinish/latin-400.css'
import '@fontsource/dinish/latin-500.css'
import '@fontsource/dinish/latin-600.css'
import '@fontsource/dinish-expanded/latin-600.css'
import '@fontsource/iosevka/latin-400.css'
import '@fontsource/jetbrains-mono/latin-400.css'
import '@fontsource/atkinson-hyperlegible/latin-400.css'
import '@fontsource/atkinson-hyperlegible/latin-700.css'
import '@fontsource/atkinson-hyperlegible/latin-ext-400.css'
import '@fontsource/opendyslexic/latin-400.css'
import '@fontsource/opendyslexic/latin-700.css'
import './styles/app.css'
import { Component, StrictMode, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './App'
import { setLanguage, t } from './lib/i18n'

// The colours of the last session, so that a light theme does not start with a dark flash.
try {
  const k = JSON.parse(localStorage.getItem('nexus-look') ?? 'null')
  if (k) {
    for (const [n, v] of Object.entries(k.vars as Record<string, string>)) document.documentElement.style.setProperty(n, v)
    Object.assign(document.documentElement.dataset, { theme: k.theme, motion: k.motion, font: k.font })
    setLanguage(k.lang)
  }
} catch { /* the defaults are fine */ }

/** A drawing error must leave a way back instead of an empty window. */
class Guard extends Component<{ children: ReactNode }, { message: string | null }> {
  state = { message: null }
  static getDerivedStateFromError = (e: Error) => ({ message: e.message })
  render() {
    if (this.state.message == null) return this.props.children
    return <div className="fatal" role="alert"><h1>{t('Something went wrong in the interface')}</h1><p>{this.state.message}</p><button type="button" className="btn primary" onClick={() => location.reload()}>{t('Reload')}</button></div>
  }
}

const asked = new URLSearchParams(location.search).get('view'), view = asked === 'quick' || asked === 'talk' ? asked : 'main'
document.documentElement.dataset.view = view
createRoot(document.getElementById('root')!).render(<StrictMode><Guard><App view={view} /></Guard></StrictMode>)
