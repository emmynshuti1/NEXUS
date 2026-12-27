// Pictures of many states for looking at by eye. Usage: node tests/visual/shots.mjs [name ...]
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from './fixture.js'
const AV = 'data:image/svg+xml;base64,' + Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#e8a05a"/><circle cx="5" cy="4" r="2.2" fill="#5a3420"/><ellipse cx="5" cy="10" rx="4" ry="3.4" fill="#234f8a"/></svg>').toString('base64')
const me = { settings: { userName: 'Alex' }, avatar: AV, suggestions: true }
const key = (k) => async (p) => { await p.keyboard.press(k); await p.waitForTimeout(250) }
const set = (tab) => async (p) => { await p.keyboard.press('Control+,'); await p.locator(`#st-${tab}`).click(); await p.waitForTimeout(250) }
const S = {
  dash: [me], assistant: [{ ...me, screen: 'assistant' }], activity: [{ ...me, screen: 'activity' }], system: [{ ...me, screen: 'system' }],
  light: [{ ...me, settings: { userName: 'Alex', theme: 'light' } }], lightA: [{ ...me, screen: 'assistant', settings: { userName: 'Alex', theme: 'light' } }], lightS: [{ screen: 'system', settings: { theme: 'light' } }], lightV: [{ screen: 'activity', settings: { theme: 'light' } }], midnight: [{ settings: { theme: 'midnight', accent: 'violet' } }], green: [{ screen: 'assistant', settings: { accent: 'green' } }], amber: [{ screen: 'system', settings: { accent: 'amber' } }],
  splash: [{ splash: true, settings: { animations: true, reducedMotion: 'off' } }, async (p) => p.waitForTimeout(450)], guide0: [{ firstRun: true, avatar: AV }], guide1: [{ firstRun: true }, async (p) => p.getByRole('button', { name: 'Next' }).click()], guide2: [{ firstRun: true }, async (p) => { for (let i = 0; i < 2; i++) await p.getByRole('button', { name: 'Next' }).click() }], guide3: [{ firstRun: true }, async (p) => { for (let i = 0; i < 3; i++) await p.getByRole('button', { name: 'Next' }).click() }], guide4: [{ firstRun: true }, async (p) => { for (let i = 0; i < 4; i++) await p.getByRole('button', { name: 'Next' }).click() }],
  tour: [{ firstRun: true }, async (p) => { for (let i = 0; i < 4; i++) await p.getByRole('button', { name: 'Next' }).click(); await p.getByRole('button', { name: 'Take the tour' }).click(); await p.waitForTimeout(300) }],
  briefing: [me, key('Control+b')], focus: [me, key('Control+Shift+F')], insights: [me, key('Control+Shift+I')], cheat: [me, key('Control+/')], help: [me, key('F1')], palette: [me, key('Control+k')], find: [{ ...me, screen: 'assistant' }, async (p) => { await p.keyboard.press('Control+f'); await p.keyboard.type('python') }],
  slash: [{ ...me, screen: 'assistant' }, async (p) => p.fill('#composer', '/')], news: [{ ...me, settings: { ...me.settings, seenVersion: '' } }, async (p) => p.waitForTimeout(300)], quick: [me, async (p) => p.getByRole('button', { name: 'Choose quick commands' }).click()],
  sGeneral: [me, set('general')], sLook: [me, set('appearance')], sAccess: [me, set('accessibility')], sVoice: [me, set('voice')], sPrivacy: [me, async (p) => { await set('privacy')(p); await p.locator('.act-group').nth(1).click(); await p.locator('.act-group').nth(1).scrollIntoViewIfNeeded() }], sKeys: [me, set('shortcuts')], sUpdates: [{ ...me, updateReady: '1.2.0' }, set('updates')],
  small: [me, null, [620, 760]], smallA: [{ ...me, screen: 'assistant' }, null, [620, 760]], smallS: [{ ...me, screen: 'system' }, null, [620, 760]], smallV: [{ ...me, screen: 'activity' }, null, [620, 760]], smallSet: [me, async (p) => { await p.keyboard.press('Control+,'); await p.waitForTimeout(200) }, [500, 600]], tiny: [{ ...me, screen: 'assistant' }, null, [500, 500]], tinyD: [me, null, [500, 500]], rail: [me, key('Control+\\')], dyslexic: [{ ...me, screen: 'assistant', settings: { font: 'dyslexic', largeTargets: true, strongFocus: true, underlineLinks: true } }], solid: [{ ...me, screen: 'assistant', settings: { solidPanels: true } }], zoomed: [me, null, [840, 470]], big: [{ ...me, screen: 'assistant', settings: { textScale: 1.6 } }],
  talk: [{ ...me, hears: 'Google Gemini', screen: 'assistant', settings: { userName: 'Alex', animations: true, reducedMotion: 'off' } }, async (p) => { await p.evaluate(() => { navigator.mediaDevices.getUserMedia = async () => { const c = new AudioContext(); return c.createMediaStreamDestination().stream } }); await p.keyboard.press('Control+Shift+M'); await p.waitForTimeout(500) }], crop: [{ pick: AV }, async (p) => { await set('general')(p); await p.locator('.profile-pic').click(); await p.waitForTimeout(300) }],
}
const view = (v) => async (p) => { await p.keyboard.press('Control+Shift+D'); await p.getByRole('tab', { name: v }).click(); await p.waitForTimeout(250) }
Object.assign(S, {
  setup: [{ ...me, noModel: true }, async (p) => p.waitForTimeout(400)], setupKey: [{ ...me, noModel: true }, async (p) => { await p.locator('.su-key input').fill('nope'); await p.getByRole('button', { name: 'Connect' }).click(); await p.locator('.su-way .primary').click(); await p.waitForTimeout(300) }], setupOk: [me, async (p) => { await p.keyboard.press('Alt+o'); await p.keyboard.press('Escape'); await p.evaluate(() => window.__fire('navigate', 'view/setup')); await p.waitForTimeout(300) }], banner: [{ ...me, noModel: true }, async (p) => { await p.keyboard.press('Escape'); await p.waitForTimeout(300) }],
  calMonth: [me, view('Month')], calWeek: [me, view('Week')], calList: [me, view('List')], calLight: [{ settings: { theme: 'light' } }, view('Week')], calSmall: [me, view('Month'), [620, 760]],
  calEvent: [me, async (p) => { await view('List')(p); await p.locator('.cal-line', { hasText: 'Team meeting' }).first().click(); await p.waitForTimeout(250) }], calForm: [me, async (p) => { await view('List')(p); await p.locator('.cal-line', { hasText: 'Dentist' }).first().click(); await p.getByRole('button', { name: 'Change', exact: true }).click(); await p.waitForTimeout(250) }], calAdd: [me, async (p) => { await view('Month')(p); await p.getByRole('button', { name: 'Add calendar' }).click(); await p.locator('.cal-way').nth(1).click(); await p.waitForTimeout(250) }], calFile: [me, async (p) => { await view('Month')(p); await p.getByRole('button', { name: 'Add calendar' }).click(); await p.locator('.cal-way').nth(0).click(); await p.waitForTimeout(250) }],
  sPlugins: [me, set('plugins')], plWide: [me, async (p) => { await set('plugins')(p); await p.locator('.pl-own .link').first().click(); await p.locator('.pl-card .btn', { hasText: 'Add' }).nth(1).click(); await p.waitForTimeout(300) }], plMake: [me, async (p) => { await set('plugins')(p); await p.locator('.cal-way').nth(2).click(); const f = p.locator('dialog input'); await f.nth(0).fill('Bus times'); await f.nth(1).fill('Next buses at a stop.'); await f.nth(2).fill('https://api.example.com/stops?name={stop}'); await f.nth(4).fill('Remera'); await p.getByRole('button', { name: 'Try it' }).last().click(); await p.waitForTimeout(300) }], plFind: [me, async (p) => { await set('plugins')(p); await p.locator('.cal-way').nth(0).click(); await p.locator('dialog input').fill('maps'); await p.keyboard.press('Enter'); await p.waitForTimeout(300) }],
  langs: [me, async (p) => { await set('general')(p); await p.getByRole('button', { name: /^Language/ }).click(); await p.waitForTimeout(300) }], sLocal: [me, set('local')],
})
// Languages from the translated files, when they are there
const pack = (c) => { try { return readFileSync(`languages/${c}.tsv`, 'utf8') } catch { return '' } }
for (const c of (process.env.LANGS ?? '').split(',').filter(Boolean)) { const o = { ...me, language: c, packs_: { [c]: pack(c) } }; Object.assign(S, { [`${c}-dash`]: [o], [`${c}-chat`]: [{ ...o, screen: 'assistant' }], [`${c}-set`]: [o, set('general')], [`${c}-cal`]: [o, async (p) => { await p.keyboard.press('Control+Shift+D'); await p.waitForTimeout(300) }], [`${c}-setup`]: [{ ...o, noModel: true }, async (p) => p.waitForTimeout(400)] }) }
const want = process.argv.slice(2)
const b = await chromium.launch({ channel: 'msedge', ignoreDefaultArgs: ['--hide-scrollbars'], args: ['--use-fake-ui-for-media-stream', '--use-fake-device-for-media-stream'] })
for (const [n, [o, act, size]] of Object.entries(S)) {
  if (want.length && !want.includes(n)) continue
  const p = await b.newPage({ viewport: { width: size?.[0] ?? 1678, height: size?.[1] ?? 937 } })
  p.on('pageerror', (e) => console.log(n, 'ERROR', e.message))
  await p.addInitScript(installFixture, o)
  await p.goto('http://localhost:5317')
  await p.waitForSelector(n === 'splash' ? '.splash' : '.app main')
  await p.waitForTimeout(300)
  try { await act?.(p) } catch (e) { console.log(n, 'FAILED', e.message.split('\n')[0]) }
  await p.waitForTimeout(150)
  await p.screenshot({ path: `tests/visual/out/${n}.png` })
  await p.close()
}
await b.close()
