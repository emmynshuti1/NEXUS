// Turns every colour of the stylesheet into a formula of the theme variables. See src/lib/theme.ts.
import { tint } from '../src/lib/theme.ts'
const HEX = /(?<![\w&-]|url\()#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})\b/g
const long = (h) => (h.length <= 5 ? '#' + [...h.slice(1)].map((c) => c + c).join('') : h)
export const transformCss = (css) => css.replace(HEX, (h) => tint(long(h)))
export default () => ({
  name: 'nexus-theme',
  enforce: 'pre',
  transform: (code, id) => (/src[\\/]styles[\\/].*\.css/.test(id) ? { code: transformCss(code), map: null } : null),
})
