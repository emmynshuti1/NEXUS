import list from '../../languages/list.txt?raw'
import { fr } from './fr'

export interface Tongue { code: string; /** Its name in the language itself. */ own: string; name: string; rtl: boolean }
/** Every language of the interface. The core reads the same file. */
export const TONGUES: Tongue[] = list.trim().split(/\r?\n/).map((l) => { const [code, own, name, dir] = l.split('|'); return { code, own, name, rtl: dir === 'rtl' } })
export const tongue = (code: string) => TONGUES.find((x) => x.code === code)

/** Letters that the typefaces of NEXUS lack. One typeface for a whole word looks better than two. */
const OTHER = new Set('vi el az ee fon gaa ak ln lua bm dyu din ff ha ve kbd ab av ce os bua sah tt ba ky kk kjh alt tyv cv udm mn tg'.split(' '))
/** Scripts whose letters are joined or stand on each other, so no space may come between them. */
const JOINED = new Set('ar as bal bn bho bo brx ckb doi dv dz fa gom gu hi km kn ks lo mai ml mni mr my ne new or pa ps sa sd shn si ta te th ug ur'.split(' '))

let lang = 'en', pack = new Map<string, string>(), numbers = new Map<string, string>()
const packs = new Map<string, Map<string, string>>()
/** FNV-1a over the letters. The core and the scripts count in the same way. */
export function number(s: string): string {
  let h = 0x811c9dc5
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 0x01000193) >>> 0
  return h.toString(16).padStart(8, '0')
}
const read = (text: string) => new Map(text.split('\n').flatMap((l): [string, string][] => { const i = l.indexOf('\t'); return i > 0 && i < l.length - 1 ? [[l.slice(0, i), l.slice(i + 1).replace(/\r$/, '')]] : [] }))
const KEPT = 'nexus-language'
/** Gives the texts of a language. The last one is kept, so that the next start speaks it from the first picture. */
export function teach(code: string, text: string) {
  packs.set(code, read(text))
  try { localStorage.setItem(KEPT, `${code}\n${text}`) } catch { /* without it the start is in English */ }
  if (code === lang) setLanguage(code)
}
export const knows = (code: string) => code === 'en' || packs.has(code)
export const forget = (code: string) => packs.delete(code)
export function setLanguage(l: string) {
  if (!tongue(l)) l = 'en'
  if (!packs.has(l) && l !== 'en') { try { const k = localStorage.getItem(KEPT) ?? ''; if (k.startsWith(`${l}\n`)) packs.set(l, read(k.slice(l.length + 1))) } catch { /* see above */ } }
  if (l !== lang || pack !== packs.get(l)) numbers = new Map()
  lang = l
  pack = packs.get(l) ?? new Map()
  const r = document.documentElement
  r.lang = l
  r.dataset.dir = tongue(l)?.rtl ? 'rtl' : 'ltr'
  r.dataset.letters = OTHER.has(l) ? 'system' : JOINED.has(l) ? 'joined' : 'own'
}
/** For dates and numbers. Windows knows most of these languages, the others use the British form. */
export const locale = () => { if (lang === 'en') return 'en-GB'; try { return Intl.DateTimeFormat.supportedLocalesOf(lang).length ? lang : 'en-GB' } catch { return 'en-GB' } }

export const language = () => lang

/** English text is the key, so a missing translation still reads correctly. */
export function t(text: string, vars?: Record<string, string | number>): string {
  let s = text
  if (lang !== 'en') {
    let n = numbers.get(text)
    if (n == null) numbers.set(text, n = number(text))
    s = pack.get(n) || (lang === 'fr' && fr[text]) || text
  }
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v))
  return s
}
/** Name of a language for a model, which understands English names best. */
export const englishName = (code: string) => tongue(code)?.name ?? 'English'
