import { afterEach, describe, expect, it } from 'vitest'
import { autoZoom } from '../../src/App'
import { bytes, clock, dated, dayLabel, duration, modelLabel, rate, setHour12, size, temp, tokens } from '../../src/lib/format'
import { bubbleFrame, panelFrame } from '../../src/lib/frames'
import { shortcutFrom, sameShortcut } from '../../src/lib/shortcuts'
import { cited } from '../../src/components/Markdown'
import { tasksIn } from '../../src/components/Meeting'
import { facts, numberIn, pageStart, places, sortRows, statsOf } from '../../src/lib/facts'
import { docked, drop, edges, fitSpot, heights, parse, stretch, widths, wrap, zone, DEFAULT_ROWS } from '../../src/lib/layout'
import { detectLanguage, guessLanguage, segment, speakable, wake, windowsVoice, wordEnd } from '../../src/lib/voice'
import { CARDS, resolve } from '../../src/lib/cards'
import { measure } from '../../src/lib/fit'
import { statusOf } from '../../src/lib/status'
import { midRow } from '../../src/screens/Dashboard'
import type { AiStatus } from '../../src/lib/types'
import { readFileSync } from 'node:fs'
import { COMMANDS, followUps, listItems } from '../../src/lib/commands'
import { follows, look, shift, tint } from '../../src/lib/theme'
// @ts-expect-error a build script without types
import { transformCss } from '../../scripts/theme-plugin.mjs'
import { findGaps, timeTicks } from '../../src/components/charts'
import { applyChat } from '../../src/store/app'
import type { Message } from '../../src/lib/types'
import { locale, number, setLanguage, t, teach, tongue, TONGUES } from '../../src/lib/i18n'
import { near } from '../../src/lib/near'
import { addDays, dateField, fromField, joinRule, monthDays, onDay, place, splitRule, timeField, weekOf } from '../../src/lib/dates'
import { compose, placeholders } from '../../src/components/Plugins'

afterEach(() => setHour12(true))
describe('formatting', () => {
  it('writes dates in Kinyarwanda, which the browser does not know', () => {
    setLanguage('rw')
    const d = new Date(2026, 11, 27)
    expect(dated(d, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })).toMatch(/^Ku cyumweru,? 27 Ukuboza 2026$/)
    expect(dated(d, { weekday: 'short' })).toBe('cyu.')
    setLanguage('de')
    expect(dated(d, { weekday: 'long' })).toBe('Sonntag')
    setLanguage('en')
  })
  it('shows midnight and noon correctly', () => {
    expect(clock(new Date(2025, 5, 16, 0, 5, 9))).toBe('12:05:09 AM')
    expect(clock(new Date(2025, 5, 16, 12, 0, 0), false)).toBe('12:00 PM')
    setHour12(false)
    expect(clock(new Date(2025, 5, 16, 0, 5, 9))).toBe('00:05:09')
  })
  it('uses honest units', () => {
    expect(bytes(8 * 1024 ** 3)).toBe('8 GB')
    expect(bytes(2.7 * 1024 ** 3)).toBe('2.7 GB')
    expect(size(3350272259)).toBe('3.4 GB')
    expect(rate(500)).toBe('500 B/s')
    expect(rate(12.4 * 1048576)).toBe('12.4 MB/s')
    expect([tokens(8192), tokens(131072), tokens(1_000_000), tokens(200_000)]).toEqual(['8K', '128K', '1M', '200K'])
    expect(duration(102720)).toBe('1d 4h 32m')
    expect(temp(52, 'F')).toBe('126°F')
  })
  it('labels days by calendar date, not by elapsed hours', () => {
    const now = new Date(2025, 5, 16, 0, 30).getTime()
    expect(dayLabel(new Date(2025, 5, 15, 23, 59).getTime(), now)).toBe('Yesterday')
    expect(dayLabel(new Date(2025, 5, 16, 23, 0).getTime(), now)).toBe('Today')
  })
  it('writes model names as in the design', () => {
    expect(modelLabel('gemma3:4b')).toBe('GEMMA 3 : 4B')
    expect(modelLabel('phi4-mini:latest')).toBe('PHI 4 MINI')
  })
})
describe('shortcuts', () => {
  const e = (o: object) => ({ key: '', code: '', ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...o })
  it('needs a modifier or a function key', () => {
    expect(shortcutFrom(e({ key: 'a', code: 'KeyA' }))).toBeNull()
    expect(shortcutFrom(e({ key: 'Control', ctrlKey: true }))).toBeNull()
    expect(shortcutFrom(e({ key: 'n', code: 'KeyN', ctrlKey: true }))).toBe('Ctrl+N')
    expect(shortcutFrom(e({ key: ' ', code: 'Space', ctrlKey: true, altKey: true }))).toBe('Ctrl+Alt+Space')
    expect(shortcutFrom(e({ key: 'F8', code: 'F8' }))).toBe('F8')
    expect(sameShortcut('ctrl+n', 'Ctrl+N')).toBe(true)
    expect(sameShortcut('', '')).toBe(false)
  })
})
describe('voice', () => {
  it('reacts only to phrases that begin with the wake word', () => {
    expect(wake('Nexus, what time is it?')).toBe('what time is it?')
    expect(wake('Hey Nexus')).toBe('')
    expect(wake('I read about the nexus of trade')).toBeNull()
  })
  it('reads prose, not markup', () => {
    expect(speakable('## Title\n**bold** `x` [link](http://a.b)\n```js\ncode()\n```')).toBe('Title bold x link Code is shown on screen.')
  })
})
describe('speech output', () => {
  /** Every part of a text, as the voice would receive it when the text is already complete. */
  const parts = (raw: string) => { const out: string[] = []; let at = 0; for (let p = segment(raw, 0, true); p; p = segment(raw, at, true)) { out.push(p.text); expect(p.end).toBeGreaterThan(at); at = p.end } return out }
  it('cuts long texts at sentences, the first part short', () => {
    const raw = 'One sentence here. '.repeat(120), p = parts(raw)
    expect(p[0]).toBe('One sentence here.')
    expect(Math.max(...p.map((x) => x.length))).toBeLessThanOrEqual(900)
    expect(p.join(' ')).toBe(raw.trim())
    expect(parts('')).toEqual([])
    expect(parts('x'.repeat(2000)).join('')).toHaveLength(2000)
  })
  it('waits for the end of a sentence while the reply is still being written', () => {
    expect(segment('Hello there, this is', 0, false)).toBeNull()
    expect(segment('Version 3.5 of the', 0, false)).toBeNull()
    expect(segment('Hello there, this is it. And', 0, false)).toEqual({ end: 24, text: 'Hello there, this is it.' })
    expect(segment('Hi. ', 0, false)).toBeNull()
    expect(segment('Hi.', 0, true)?.text).toBe('Hi.')
    expect(segment('你好，我是助手，很高兴见到你。然后', 0, false)?.text).toBe('你好，我是助手，很高兴见到你。')
  })
  it('does not take the number of a list item for a sentence', () => { expect(segment('First we plan it\n2. Then', 5, false, false)?.text).toBe('we plan it') })
  it('treats a block of code as one part', () => {
    const code = '```js\na. b\n```\nThen this.'
    expect(segment(code, 0, false)).toEqual({ end: 15, text: 'Code is shown on screen.' })
    expect(segment('```js\na. b', 0, false)).toBeNull()
    expect(segment('Look at this code:\n```js\nx', 0, false)?.text).toBe('Look at this code:')
  })
  it('never shows half a word', () => { expect([wordEnd('one two three', 5, 13), wordEnd('one two three', 11, 13), wordEnd('one', 9, 3)]).toEqual([7, 13, 3]) })
  it('leaves tables and addresses out', () => { expect(speakable('| a | b |\n|---|---|\n| 1 | 2 |\nsee https://a.b/c now')).toBe('a b 1 2 see now') })
  it('guesses the language for the offline voice', () => {
    expect([guessLanguage('Le chat est dans la maison et il dort', 'en'), guessLanguage('The cat is in the house', 'fr'), guessLanguage('こんにちは', 'en'), guessLanguage('مرحبا', 'en'), guessLanguage('OK', 'fr')]).toEqual(['fr', 'en', 'ja', 'ar', 'fr'])
  })
})
describe('themes', () => {
  it('returns the design itself for the original look', () => {
    const k = look('dark', 'blue', 0, true)
    expect([k.hue, k.lb, k.lk, k.light, shift('#1f5f98', k)]).toEqual([0, 0, 1, false, '#1f5f98'])
  })
  it('moves only the blues', () => { expect([follows('#1f5f98'), follows('#35eba6'), follows('#ff6b81'), follows('#1E9DFF'), follows('#ffffff')]).toEqual([true, false, false, false, false]) })
  it('follows Windows', () => { expect([look('system', 'blue', 0, true).light, look('system', 'blue', 0, false).light]).toEqual([false, true]) })
  it('changes colours but not references', () => {
    const css = transformCss('a{color:#abc;fill:url(#abc);background:linear-gradient(#0f3357,#0f335788)}#root{top:0}')
    expect(css).toContain(`color:${tint('#aabbcc')}`)
    expect(css).toContain('url(#abc)')
    expect(css.match(/oklch/g)).toHaveLength(3)
    expect(css).toContain('#root{top:0}')
  })
})
describe('commands', () => {
  it('finds list items for tasks', () => { expect(listItems('Plan:\n- [x] **Buy** milk\n2. Call `Ann`\ntext')).toEqual(['Buy milk', 'Call Ann']) })
  it('suggests what fits the reply', () => {
    const f = (content: string) => followUps({ content } as Message).map((x) => x.label)
    expect(f('```js\n1\n```')).toContain('Explain the code')
    expect(f('- a\n- b\n- c')).toContain('Turn into tasks')
    expect(f('x'.repeat(900))).toContain('Make it shorter')
  })
  it('has a default shortcut for every command and a command for every shortcut', () => {
    const rs = readFileSync('src-tauri/src/settings.rs', 'utf8'), ids = [...rs.slice(rs.indexOf('fn default_shortcuts')).matchAll(/^ {8}\("(\w+)", "/gm)].map((m) => m[1])
    expect(ids.length).toBeGreaterThanOrEqual(100)
    expect([...ids].sort()).toEqual(Object.keys(COMMANDS).sort())
    const keys = readFileSync('src-tauri/src/hotkeys.rs', 'utf8').match(/GLOBAL: &\[&str\] = &\[([^\]]+)\]/)![1].match(/\w+/g)
    expect(Object.entries(COMMANDS).filter(([, c]) => c.global).map(([id]) => id)).toEqual(keys)
  })
  it('offers only cards the assistant can name', () => {
    const rs = readFileSync('src-tauri/src/extra.rs', 'utf8').match(/"show_or_hide_card"[^\n]*"enum":\[([^\]]+)\]/)![1]
    for (const id of rs.match(/\w+/g)!) expect(CARDS[id], id).toBeTruthy()
  })
  it('knows every command by a unique name', () => { const l = Object.values(COMMANDS).map((c) => c.label); expect(new Set(l).size).toBe(l.length) })
})
describe('finding in a file', () => {
  const text = '[Page 1]\nOne tree. A Tree again.\n\n[Page 2]\nNothing here.\n\n[Page 12]\nThe last tree'
  it('names the page and the how manieth place on it', () => {
    expect(places(text, 'tree').map((p) => [p.page, p.nth, p.hit])).toEqual([[1, 0, 'tree'], [1, 1, 'Tree'], [12, 0, 'tree']])
    expect(places(text, 'tree')[1].after).toBe(' again.')
    expect(places('No pages, one tree', 'tree')[0]).toMatchObject({ page: 0, before: 'No pages, one ' })
  })
  it('does not find the marks of the pages themselves', () => { expect([places(text, 'page').length, places(text, 'x').length, places(text, '').length]).toEqual([0, 0, 0]) })
  it('knows where a page begins', () => { expect(text.slice(pageStart(text, 12)).trim()).toBe('The last tree'); expect(pageStart(text, 99)).toBe(0) })
})
describe('layout', () => {
  const plain = { text: 1, icon: 1, font: 'nexus' }
  it('is the design at the size of the design', () => { expect(measure(1678, 937, plain)).toMatchObject({ classes: '', grow: 1, tall: false }) })
  it('gives larger text the layout of a smaller window', () => {
    expect(measure(1678, 937, { ...plain, text: 1.5 }).classes).toContain('w1250')
    expect(measure(1678, 937, { ...plain, icon: 1.6 }).grow).toBeGreaterThan(1.1)
    expect(measure(1678, 937, { ...plain, text: 0.8 }).grow).toBe(1)
  })
  it('notices room to spare after zooming out', () => { expect(measure(3356, 1874, plain)).toMatchObject({ tall: true, wide: true }) })
  it('keeps the notch of the timeline only while its title fits', () => {
    expect(midRow(1357, 4, 1, true)).toEqual({ notch: true, share: '627fr' })
    expect(midRow(1357, 4, 1.1, true)).toMatchObject({ notch: true, share: expect.stringMatching(/px$/) })
    expect(midRow(1357, 4, 1.5, true).notch).toBe(false)
    expect(midRow(1357, 4, 1, false).notch).toBe(false)
  })
  it('shows extra cards when there is room or when asked to', () => {
    expect([resolve('notes', {}, false), resolve('notes', {}, true), resolve('notes', { notes: 'on' }, false), resolve('cpu', { cpu: 'off' }, true), resolve('core', { core: 'fold' }, false), resolve('cpu', { cpu: 'fold' }, false)]).toEqual(['off', 'on', 'on', 'off', 'fold', 'on'])
  })
})
describe('connection', () => {
  const ai = (state: AiStatus['state'], local = false): AiStatus => ({ state, local, providerName: 'X' })
  it('never says online in one place and offline in another', () => {
    for (const state of ['online', 'busy', 'offline', 'unknown', 'blocked', 'none'] as const) for (const local of [true, false]) for (const net of [true, false]) {
      const s = statusOf(net, ai(state, local))
      if (s.ok && state !== 'none' && state !== 'unknown') expect(s.aiOk, `${state} ${local} ${net}`).toBe(true)
      if (!net && !local && state !== 'none' && state !== 'blocked') expect([s.word, s.ai]).toEqual(['Offline', 'OFFLINE'])
    }
    expect(statusOf(true, ai('busy'))).toMatchObject({ ok: false, word: 'AI busy', ai: 'BUSY' })
    expect(statusOf(true, ai('unknown'))).toMatchObject({ ok: true, ai: 'READY' })
  })
})
describe('charts and frames', () => {
  it('finds stretches without readings', () => { expect(findGaps([0, 1, 2, 9, 10, 30], 5)).toEqual([[2, 9], [10, 30]]); expect(findGaps([0, 9], 5, 1)).toEqual([]) })
  it('puts ticks on round times', () => {
    const from = new Date(2025, 5, 16, 0, 7).getTime()
    expect(timeTicks(from, from + 20 * 3_600_000, true).map((t) => t.label)).toEqual(['4AM', '8AM', '12PM', '4PM', '8PM'])
  })
  it('produces valid SVG', () => {
    for (const f of [panelFrame({ corner: '#fff', edge: '#fff', edgeMid: '#fff', inner: '#fff', glow: 1, ticks: 'both' }), bubbleFrame(1, false)]) {
      const doc = new DOMParser().parseFromString(decodeURIComponent(f.slice(24, -2)), 'image/svg+xml')
      expect(doc.querySelector('parsererror')).toBeNull()
    }
  })
  it('scales the interface within readable limits', () => {
    expect(autoZoom(1678, 937, 1)).toBe(1)
    expect(autoZoom(3840, 2160, 1)).toBeCloseTo(2.29, 1)
    expect(autoZoom(1280, 720, 1)).toBe(0.84)
    expect(autoZoom(3440, 1440, 1)).toBeCloseTo(1.54, 1)
  })
})
describe('chat events', () => {
  const m = (id: number, x = {}) => ({ id, conversationId: 1, role: 'assistant', content: '', reasoning: '', status: 'streaming', tools: [], ...x }) as unknown as Message
  it('streams, finishes, truncates, and ignores duplicates', () => {
    let l = applyChat([], { type: 'start', conversationId: 1, user: m(1, { role: 'user' }), assistant: m(2) })
    l = applyChat(l, { type: 'start', conversationId: 1, user: m(1), assistant: m(2) })
    expect(l).toHaveLength(2)
    l = applyChat(l, { type: 'delta', conversationId: 1, id: 2, text: 'Hel', reasoning: 'r' })
    l = applyChat(l, { type: 'delta', conversationId: 1, id: 2, text: 'lo', reasoning: '' })
    expect([l[1].content, l[1].reasoning]).toEqual(['Hello', 'r'])
    l = applyChat(l, { type: 'done', conversationId: 1, message: m(2, { content: 'Hello', status: 'ok' }) })
    expect(l[1].status).toBe('ok')
    expect(applyChat(l, { type: 'truncate', conversationId: 1, from: 2 })).toHaveLength(1)
  })
})

describe('the right voice', () => {
  const win = [['Mark', 'en-US'], ['Zira', 'en-US'], ['Hortense', 'fr-FR']].map(([n, lang]) => ({ voiceURI: n, lang }))
  it('never lets an English voice read French', () => {
    expect(windowsVoice(win, 'fr', 'Mark')?.voiceURI).toBe('Hortense')
    expect(windowsVoice(win, 'en', 'Zira')?.voiceURI).toBe('Zira')
    expect(windowsVoice(win, 'es', 'Mark')).toBeUndefined()
  })
  it.each([
    ["Bonjour Emmy ! C'est noté, je peux tout à fait parler français avec vous à partir de maintenant.", 'fr'], ['Bonjour !', 'fr'], ['Hola, ¿cómo estás? Puedo ayudarte con eso.', 'es'], ['Guten Morgen! Ich kann dir heute gern helfen.', 'de'], ['Habari yako rafiki, naweza kusaidia leo?', 'sw'],
    ['Muraho! Nshobora kugufasha uyu munsi, amakuru yawe?', 'rw'], ['Olá! Eu posso ajudar você com isso hoje.', 'pt'], ['Ciao! Come stai oggi? Posso aiutare.', 'it'], ['Привет, как дела?', 'ru'], ['Привіт, як твої справи сьогодні?', 'uk'], ['مرحبا كيف حالك', 'ar'], ['你好，很高兴见到你', 'zh'], ['Merhaba! Bugün nasıl yardımcı olabilirim?', 'tr'], ['Sure! Here is what I can do for you.', 'en'],
  ])('knows the language of %s', (text, lang) => expect(detectLanguage(text, 'en').lang).toBe(lang))
  it('leans on the question when a text says too little', () => { expect(detectLanguage('OK 42', 'fr')).toEqual({ lang: 'fr', sure: false }); expect(detectLanguage('The cat is in the house and it is asleep', 'fr').lang).toBe('en') })
})
describe('moving cards', () => {
  const rows = (l: ReturnType<typeof drop>) => (l.rows?.dashboard ?? DEFAULT_ROWS.dashboard!).map((r) => r.join(' '))
  it('swaps, inserts and makes rows', () => {
    expect(rows(drop({}, 'dashboard', 'feed', { kind: 'swap', with: 'quick' }))).toEqual(['hero quick', 'cpu memory storage battery timeline', 'monitor feed recent', 'reminders notes healthCard'])
    expect(rows(drop({}, 'dashboard', 'cpu', { kind: 'beside', of: 'feed', after: true }))[0]).toBe('hero feed cpu')
    expect(rows(drop({}, 'dashboard', 'hero', { kind: 'row', of: 'monitor', after: false }))).toEqual(['feed', 'cpu memory storage battery timeline', 'hero', 'monitor quick recent', 'reminders notes healthCard'])
    expect(rows(drop({}, 'dashboard', 'quick', { kind: 'row', of: 'recent', after: true }))[3]).toBe('quick')
    expect(drop({}, 'assistant', 'core', { kind: 'beside', of: 'stats', after: true }).rows?.assistant).toEqual([['stats'], ['core'], ['actionsA'], ['saved']])
  })
  it('never loses a card, whatever is done', () => {
    const all = DEFAULT_ROWS.dashboard!.flat(), n = all.length
    let l: ReturnType<typeof drop> = {}, seed = 7
    const next = (m: number) => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed % m }
    for (let i = 0; i < 3000; i++) {
      const id = all[next(n)], of = all[next(n)], after = next(2) === 1
      l = drop(l, 'dashboard', id, next(9) === 0 ? { kind: 'free', spot: { x: 0.1, y: 0.1, w: 0.3, h: 0.3 } } : next(9) === 0 ? { kind: 'home' } : ([{ kind: 'swap', with: of }, { kind: 'beside', of, after }, { kind: 'row', of, after }] as const)[next(3)])
      expect(l.rows!.dashboard!.flat().sort()).toEqual([...all].sort())
      expect(l.rows!.dashboard!.every((r) => r.length)).toBe(true)
    }
    expect(parse(JSON.parse(JSON.stringify(l)))).toEqual(l)
  })
  it('puts a free card back where it was', () => { const l = drop({}, 'dashboard', 'quick', { kind: 'free', spot: { x: 0, y: 0, w: 0.3, h: 0.3 } }); expect(docked(l, 'dashboard', () => false)[2]).toEqual(['monitor', 'recent']); expect(docked(drop(l, 'dashboard', 'quick', { kind: 'home' }), 'dashboard', () => false)[2]).toEqual(['monitor', 'quick', 'recent']) })
  it('repairs what is stored', () => {
    expect(parse(null)).toEqual({}); expect(parse('x')).toEqual({}); expect(parse({ rows: { dashboard: 5 }, floats: { nobody: {}, cpu: { x: 9, y: -1, w: 'a', h: 0.5 } } })).toEqual({ floats: { cpu: { x: 1, y: 0, w: 0.3, h: 0.5 } } })
    expect(parse({ rows: { system: [['logs', 'logs', 'x'], [], ['gauges']] } }).rows!.system!.flat().sort()).toEqual(DEFAULT_ROWS.system!.flat().sort())
    expect(parse({ bar: { w: 9999, right: 'yes' } })).toEqual({ bar: { w: 460 } })
  })
  it('keeps the shares of the design for cards without a size of their own', () => {
    const d = { a: 100, b: 200, c: 300 }
    expect(widths(['a', 'b', 'c'], d)).toEqual([100, 200, 300])
    expect(widths(['a', 'b', 'c'], d, { a: { w: 200 }, b: { w: 400 }, c: { w: 600 } })).toEqual([200, 400, 600])
    // A card that comes into a row in which others were made larger
    expect(widths(['a', 'c'], d, { a: { w: 200 } })).toEqual([200, 600])
  })
  it('scrolls when the rows together are taller than the screen', () => {
    const rows = [['a'], ['b']], d = [{ least: 100, share: 200 }, { least: 100, share: 300 }]
    expect(heights(rows, d)).toBe('minmax(100px, 200fr) minmax(100px, 300fr)')
    expect(heights(rows, d, { a: { h: 400 }, b: { h: 300 } }, 500)).toBe('minmax(400px, 400fr) minmax(300px, 300fr)')
    expect(heights(rows, d, { a: { h: 200 }, b: { h: 300 } }, 500)).toBe('minmax(100px, 200fr) minmax(100px, 300fr)')
  })
  it('moves only the edge that was taken, and never beyond the smallest size', () => {
    const box = { left: 100, top: 100, right: 400, bottom: 300 }, s = { x: 100, y: 100, w: 300, h: 200 }, min = { w: 210, h: 130 }
    expect([edges(box, 250, 200), edges(box, 402, 200), edges(box, 98, 101), edges(box, 500, 500)]).toEqual([null, { l: false, r: true, t: false, b: false }, { l: true, r: false, t: true, b: false }, null])
    expect(stretch(s, edges(box, 98, 200)!, -50, 9, 1000, 800, min)).toEqual({ x: 50, y: 100, w: 350, h: 200 })
    expect(stretch(s, edges(box, 98, 200)!, 500, 0, 1000, 800, min)).toEqual({ x: 190, y: 100, w: 210, h: 200 })
    expect(stretch(s, edges(box, 402, 302)!, 9000, 9000, 1000, 800, min)).toEqual({ x: 100, y: 100, w: 900, h: 700 })
  })
  it('reads stored sizes and leaves out what makes no sense', () => { expect(parse({ sizes: { cpu: { w: 200, h: -5 }, nobody: { w: 9 }, hero: 'x', feed: { h: 1e9 } }, side: { assistant: 0.4, dashboard: 0.4, activity: 'x' } })).toEqual({ sizes: { cpu: { w: 200, h: 60 }, feed: { h: 6000 } }, side: { assistant: 0.4 } }) })
  it('gives a crowded row a second line', () => { expect(wrap([['timeline', 'storage', 'battery', 'quick', 'recent'], ['hero']], 1400, 1)).toEqual([['timeline', 'storage', 'battery', 'quick', 'recent'], ['hero']]); expect(wrap([['timeline', 'storage', 'battery', 'quick', 'recent']], 1100, 1)).toEqual([['timeline', 'storage', 'battery', 'quick'], ['recent']]); expect(wrap([['hero', 'feed']], 300, 1)).toEqual([['hero'], ['feed']]) })
  it('knows where a card would go', () => {
    const b = [{ id: 'a', l: 0, t: 0, r: 400, b: 200 }, { id: 'b', l: 412, t: 0, r: 800, b: 200 }]
    expect(zone(b, 'x', 200, 100, false)).toEqual({ kind: 'swap', with: 'a' }); expect(zone(b, 'x', 5, 100, false)).toEqual({ kind: 'beside', of: 'a', after: false }); expect(zone(b, 'x', 600, 195, false)).toEqual({ kind: 'row', of: 'b', after: true })
    expect(zone(b, 'x', 100, 60, false)).toBeNull(); expect(zone(b, 'a', 200, 100, false)).toBeNull(); expect(zone(b, 'x', 5, 100, true)).toBeNull()
    expect(fitSpot({ x: 900, y: -50, w: 100, h: 300 }, 1000, 500)).toEqual({ x: 0.79, y: 0, w: 0.21, h: 0.6 })
  })
})
describe('looking into files', () => {
  it('reads numbers in both ways of writing', () => { expect(['1,234.50', '1.234,50', '€ 12', '3,5', '1,000', '12%', '2026-01-02', 'abc', '-7', ''].map(numberIn)).toEqual([1234.5, 1234.5, 12, 3.5, 1000, 12, null, null, -7, null]) })
  it('sorts numbers as numbers and leaves gaps at the end', () => { const r = [['b', '10'], ['a', '9'], ['c', ''], ['d', '100']]; expect(sortRows(r, 1, false).map((x) => x[0]).join('')).toBe('abdc'); expect(sortRows(r, 1, true).map((x) => x[0]).join('')).toBe('dbac') })
  it('sums only columns of numbers', () => { expect(statsOf(['1', '2', '', '3'])).toMatchObject({ numbers: 3, sum: 6, min: 1, max: 3 }); expect(statsOf(['a', 'b', 'a', '4'])).toMatchObject({ numbers: 0, different: 3 }) })
  it('finds what matters in a text', () => { const f = facts('Pay RWF 250,000 to anna@example.org by 14 March 2026 or 3 mai 2026. Call +250 788 123 456. See https://a.example/x.'); const of = (k: string) => f.list.find((x) => x.kind === k)?.items; expect([of('money'), of('mail'), of('date'), of('phone'), of('link')]).toEqual([['RWF 250,000'], ['anna@example.org'], ['14 March 2026', '3 mai 2026'], ['+250 788 123 456'], ['https://a.example/x']]) })
  it('turns a mark into a way to the page', () => { expect(cited('It grew [my report.pdf, p. 12].')).toContain('(#file/12/my%20report.pdf)'); expect(cited('[a.pdf](x) and [note]')).toBe('[a.pdf](x) and [note]') })
  it('finds the tasks in meeting notes', () => { expect(tasksIn('# A\n- [ ] **Ann**: send it\n- [x] done\n* [ ] Bob: call')).toEqual(['Ann: send it', 'Bob: call']) })
})

describe('languages', () => {
  it('counts texts like the core does', () => {
    expect([number('Settings'), number('“{name}” – é')]).toEqual(['4b058728', '4c0fdb3f'])
  })
  it('knows every language once, with its own name', () => {
    expect(TONGUES.length).toBeGreaterThan(200)
    expect(new Set(TONGUES.map((x) => x.code)).size).toBe(TONGUES.length)
    expect(tongue('rw')?.own).toBe('Kinyarwanda')
    expect(TONGUES.filter((x) => x.rtl).map((x) => x.code)).toContain('ar')
  })
  it('uses the texts of a language, and English for what is missing', () => {
    teach('rw', `${number('Settings')}\tIgenamiterere\n${number('Remove {name}')}\tKuraho {name}\nbroken line\n`)
    setLanguage('rw')
    expect([t('Settings'), t('Remove {name}', { name: 'X' }), t('Dashboard')]).toEqual(['Igenamiterere', 'Kuraho X', 'Dashboard'])
    expect(document.documentElement.lang).toBe('rw')
    setLanguage('nonsense')
    expect([t('Settings'), locale()]).toEqual(['Settings', 'en-GB'])
    setLanguage('fr')
    expect(t('Settings')).toBe('Réglages')
    setLanguage('en')
  })
  it('proposes the languages of the computer', () => {
    expect(near(['fr-RW', 'rw-RW', 'en-US', 'zh-Hant-TW', 'tl-PH', 'xx'])).toEqual(['fr', 'rw', 'en', 'zh-TW', 'fil'])
  })
})

describe('calendar', () => {
  const at = (d: number, h = 0, m = 0) => new Date(2026, 2, d, h, m).getTime()
  it('begins a week where people do', () => {
    expect(new Date(weekOf(at(11, 15), 1)).getDate()).toBe(9)
    expect(new Date(weekOf(at(11, 15), 7)).getDate()).toBe(8)
    expect(weekOf(at(8), 7)).toBe(at(8))
    expect(monthDays(at(20), 1)[0]).toBe(new Date(2026, 1, 23).getTime())
    expect(monthDays(at(20), 1)).toHaveLength(42)
  })
  it('counts days and not hours, also when the clocks change', () => {
    for (let d = 1; d < 370; d++) expect(new Date(addDays(at(1), d)).getHours()).toBe(0)
  })
  it('knows which events touch a day', () => {
    const e = [{ start: at(9, 23), end: at(10, 1) }, { start: at(10), end: at(11) }, { start: at(11), end: at(11) }]
    expect([onDay(e, at(9)).length, onDay(e, at(10)).length, onDay(e, at(11)).length, onDay(e, at(12)).length]).toEqual([1, 2, 1, 0])
  })
  it('puts events of the same time side by side', () => {
    const p = place([{ start: at(9, 9), end: at(9, 11) }, { start: at(9, 10), end: at(9, 12) }, { start: at(9, 11), end: at(9, 12) }, { start: at(9, 14), end: at(9, 14) }, { start: at(8, 20), end: at(9, 1) }], at(9))
    expect(p.map((x) => [x.column, x.columns, x.top])).toEqual([[0, 1, 0], [0, 2, 540], [1, 2, 600], [0, 2, 660], [0, 1, 840]])
    expect(p[4].height).toBe(25)
  })
  it('reads and writes dates and rules', () => {
    expect([dateField(at(9)), timeField(at(9, 8, 5)), fromField('2026-03-09'), fromField('2026-03-09T08:05')]).toEqual(['2026-03-09', '2026-03-09T08:05', at(9), at(9, 8, 5)])
    expect(splitRule('FREQ=WEEKLY;UNTIL=20260131T235959Z;BYDAY=MO')).toEqual({ rhythm: 'FREQ=WEEKLY;BYDAY=MO', until: '2026-01-31' })
    expect([joinRule('FREQ=DAILY', '2026-01-31'), joinRule('', '2026-01-31'), joinRule('FREQ=DAILY', '')]).toEqual(['FREQ=DAILY;UNTIL=20260131', '', 'FREQ=DAILY'])
  })
})

describe('own plugins', () => {
  it('makes a plugin from the form', () => {
    const m = compose({ name: 'Bus', does: 'Next buses', url: 'https://a.org/x/{line}?q={stop}&k=a%20b', header: 'X-Key', writes: true, body: '{"n": "{count}"}', hints: { stop: 'Name of the stop' } })
    const a = m.actions![0]
    expect(a.required).toEqual(['line', 'stop', 'count'])
    expect([a.request!.url, a.request!.query, a.request!.method, a.request!.body, a.request!.headers]).toEqual(['https://a.org/x/{line}', { q: '{stop}', k: 'a b' }, 'POST', { n: '{count}' }, { 'X-Key': '{option.key}' }])
    expect([a.parameters.stop.description, a.parameters.line.description]).toEqual(['Name of the stop', 'line'])
    expect(placeholders('{a} {a} {} {b c}')).toEqual(['a'])
  })
})
