import { fr } from './fr'

let lang = 'en'
export const setLanguage = (l: string) => {
  lang = l
  document.documentElement.lang = l
}
export const locale = () => (lang === 'fr' ? 'fr-FR' : 'en-GB')

/** English text is the key, so a missing translation still reads correctly. */
export function t(text: string, vars?: Record<string, string | number>): string {
  let s = (lang === 'fr' && fr[text]) || text
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v))
  return s
}
