// Renders the README screenshots, the banner and the social preview from the running interface with demonstration data.
// Needs `npm run dev`. Usage: node scripts/images.mjs
import { readdirSync, readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from '../tests/visual/fixture.js'
const version = JSON.parse(readFileSync('package.json', 'utf8')).version, url = 'http://localhost:5317', out = 'docs/images'
const b = await chromium.launch({ channel: 'msedge', args: ['--ignore-gpu-blocklist', '--use-angle=d3d11'] })
const open = async (o, w = 1678, h = 937, s = 1) => { const p = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: s }); await p.addInitScript(installFixture, { version, ...o }); await p.goto(url); await p.waitForSelector('.app main'); await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(700); return p }
for (const screen of ['dashboard', 'assistant', 'system', 'activity']) { const p = await open({ screen }); await p.screenshot({ path: `${out}/${screen}.png` }); await p.close() }
{ const p = await open({}); await p.keyboard.press('Control+,'); await p.locator('#st-local').click(); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/local-models.png` }); await p.close() }
{ // what 1.6 brought: the first minutes, the calendar, plugins and languages
  const alex = { settings: { userName: 'Alex' } }, take = async (p, name) => { await p.mouse.move(2, 930); await p.waitForTimeout(500); await p.screenshot({ path: `${out}/${name}.png` }); await p.close() }
  await take(await open({ ...alex, noModel: true }), 'setup')
  { const p = await open(alex); await p.keyboard.press('Control+Shift+D'); await p.getByRole('tab', { name: 'Week' }).click(); await take(p, 'calendar') }
  const catalog = JSON.parse(readFileSync('src-tauri/plugins/catalog.json', 'utf8')), total = readFileSync('languages/keys.txt', 'utf8').split('\n').filter(Boolean).length
  const tongues = [{ code: 'en', done: 100, own: 0 }, { code: 'fr', done: 100, own: 0 }, ...readdirSync('languages').filter((f) => f.endsWith('.tsv')).map((f) => ({ code: f.slice(0, -4), own: 0, done: Math.floor(readFileSync(`languages/${f}`, 'utf8').split('\n').filter(Boolean).length * 100 / total) }))]
  { const p = await open({ ...alex, catalog }); await p.keyboard.press('Control+,'); await p.locator('#st-plugins').click(); await take(p, 'plugins') }
  { const p = await open({ ...alex, tongues }); await p.keyboard.press('Control+,'); await p.locator('#st-general').click(); await p.getByRole('button', { name: /^Language/ }).click(); await take(p, 'languages') }
}
{ const p = await open({ settings: { userName: 'Alex', theme: 'light' } }); await p.screenshot({ path: `${out}/light.png` }); await p.close() }
{ const p = await open({ settings: { userName: 'Alex', theme: 'midnight', accent: 'violet' } }); await p.keyboard.press('Control+b'); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/briefing.png` }); await p.close() }
{ const p = await open({ screen: 'dashboard' }, 2397, 1339); await p.screenshot({ path: `${out}/zoomed-out.png` }); await p.close() }
{ const p = await open({}); await p.keyboard.press('Alt+a'); await p.waitForTimeout(300); await p.screenshot({ path: `${out}/cards.png` }); await p.close() }
{ // the small window for speaking, over a page of plain colour
  const p = await b.newPage({ viewport: { width: 330, height: 190 }, deviceScaleFactor: 2 }); await p.addInitScript(installFixture, { version, settings: { userName: 'Alex' } }); await p.goto(`${url}/?view=talk`); await p.waitForSelector('.talk-win'); await p.evaluate(() => document.fonts.ready)
  await p.fill('.talk-win form input', 'Fill in this form with my address, please.'); await p.keyboard.press('Enter'); await p.waitForTimeout(250)
  await p.evaluate(() => { const id = 500 + window.__calls.findIndex((c) => c[0] === 'chat_send') + 1; window.__fire('chat', { type: 'reset', conversationId: 5, id }); window.__fire('chat', { type: 'tools', conversationId: 5, id, tools: [{ id: 'a', name: 'fill_form', title: 'Fill in a form', detail: '', status: 'running', result: '' }] }) }); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/talk.png` }); await p.close()
}
{ // help with marked text
  const p = await b.newPage({ viewport: { width: 330, height: 232 }, deviceScaleFactor: 2 }); await p.addInitScript(installFixture, { version, marked: { text: 'i has went to the market yesterday and buyed two apple', program: 'Letter', window: 1 } }); await p.goto(`${url}/?view=talk`); await p.waitForSelector('.talk-win'); await p.evaluate(() => document.fonts.ready)
  await p.evaluate(() => window.__fire('run-command', 'writeTools')); await p.waitForSelector('.talk-write blockquote'); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/writing.png` }); await p.close()
}
{ // looking into a file, with a page made for the picture
  const r = await b.newPage({ viewport: { width: 1000, height: 1414 } }); const bars = [38, 52, 47, 66, 71, 90].map((h, i) => `<i style="height:${h * 3}px"><b>${['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun'][i]}</b></i>`).join('')
  await r.setContent(`<style>body{margin:0;padding:80px 90px;font:23px/1.55 Calibri,sans-serif;color:#1d2935}h1{font-size:46px;color:#17456f;margin:0 0 6px}h2{font-size:30px;color:#17456f;margin:44px 0 12px}small{color:#5b7085}div{display:flex;gap:26px;align-items:flex-end;height:300px;border-bottom:2px solid #9db4cc}i{flex:1;background:#2f8fd8;position:relative;font-style:normal}i b{position:absolute;bottom:-36px;left:0;right:0;text-align:center;font-size:18px;font-weight:400}</style><h1>Half-year report</h1><small>Sunrise Bakery, 30 June 2026</small><h2>Summary</h2><p>Revenue grew to $48,200, which is 21% more than last year. The second shop opened on 14 March 2026 and has paid for itself since May.</p><h2>Orders by month</h2><div>${bars}</div><p style="margin-top:70px">Most orders came from offices nearby. From September on, a second oven is needed. The offer of $6,900 is valid until 31 July 2026.</p>`)
  const shot = (await r.screenshot()).toString('base64'); await r.close()
  const p = await open({ screen: 'assistant', files: true }); await p.evaluate((x) => { const i = window.__TAURI_INTERNALS__, old = i.invoke, bytes = Uint8Array.from(atob(x), (c) => c.charCodeAt(0)).buffer; i.invoke = async (c, a) => c === 'preview_page' ? bytes.slice(0) : c === 'preview_words' ? [] : c === 'preview_open' ? { name: 'Half-year report.pdf', ending: 'pdf', kind: 'pdf', size: 218_000, view: 'pages', here: true, truncated: false, changed: Date.now(), pages: [[595, 842], [595, 842]], text: '[Page 1]\nHalf-year report. Sunrise Bakery, 30 June 2026. Revenue grew to $48,200, which is 21% more than last year. The second shop opened on 14 March 2026. Orders by month. Orders came from offices. More orders in June. The offer of $6,900 is valid until 31 July 2026. Write to office@example.org.\n' } : old(c, a) }, shot)
  await p.locator('.me .file-look').first().click(); await p.waitForTimeout(900); await p.screenshot({ path: `${out}/preview.png` }); await p.close()
}
{ const p = await open({ settings: { userName: 'Alex', layout: { bar: { right: true }, rows: { dashboard: [['hero', 'timeline'], ['monitor', 'quick'], ['cpu', 'memory', 'storage', 'battery', 'recent'], ['feed', 'notes']] }, floats: { feed: { x: 0.56, y: 0.36, w: 0.27, h: 0.33 } } }, cards: { reminders: 'off', notes: 'off', healthCard: 'off' } } }); await p.screenshot({ path: `${out}/arranged.png` }); await p.close() }
const hero = await open({ screen: 'dashboard' }, 1678, 937, 2)
await hero.addStyleTag({ content: '.hero-tx,.hero-state,.hero-core,.hero-frame{display:none!important}.hero::after{display:none}' })
const globe = (await hero.locator('.hero-in').screenshot()).toString('base64')
await hero.close()
const icon = readFileSync('scripts/icon.svg', 'utf8')
const font = (f) => `url(data:font/woff2;base64,${readFileSync(`node_modules/@fontsource/${f}`).toString('base64')})`
const page = async (w, h, big, file) => {
  const p = await b.newPage({ viewport: { width: w, height: h } })
  await p.setContent(`<style>@font-face{font-family:W;src:${font('dinish-expanded/files/dinish-expanded-latin-600-normal.woff2')}}@font-face{font-family:D;src:${font('dinish/files/dinish-latin-400-normal.woff2')}}
  *{margin:0;box-sizing:border-box}body{width:${w}px;height:${h}px;background:#000b1c;overflow:hidden;position:relative;font-family:D;color:#a9d2fa}
  .g{position:absolute;right:${big ? -150 : -60}px;top:50%;transform:translateY(-50%);width:${big ? 1250 : 1180}px;mask:linear-gradient(90deg,transparent 12%,#000 42%),linear-gradient(transparent,#000 13%,#000 84%,transparent);mask-composite:intersect}
  .t{position:absolute;left:${big ? 78 : 88}px;top:50%;transform:translateY(-50%)}svg{width:${big ? 116 : 92}px;height:auto;display:block;margin-bottom:${big ? 30 : 20}px;filter:drop-shadow(0 0 22px #0a84ff88)}
  h1{font:600 ${big ? 92 : 80}px/1 W;letter-spacing:.2em;color:#45dcff;text-shadow:0 0 34px #0a8cf0}h2{font:400 ${big ? 29 : 25}px D;letter-spacing:.075em;color:#37b4e2;margin-top:14px}p{font-size:${big ? 24 : 21}px;margin-top:${big ? 30 : 20}px;line-height:1.45;max-width:560px}
  .f{position:absolute;inset:0;width:auto!important;margin:0!important;filter:none!important}</style>
  <img class="g" src="data:image/png;base64,${globe}"><svg class="f" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" fill="none" stroke="#1f66a4" stroke-width="1.5"><path d="M34 14H${w - 34}L${w - 14} 34V${h - 34}L${w - 34} ${h - 14}H34L14 ${h - 34}V34Z"/><path stroke="#4fb4f2" stroke-width="2.5" d="M14 74V34L34 14H84M${w - 84} 14h50l20 20v40M${w - 14} ${h - 74}v40l-20 20h-50M84 ${h - 14}H34L14 ${h - 34}v-40"/></svg><div class="t">${icon}<h1>NEXUS</h1><h2>DIGITAL COMMAND CENTER</h2><p>Local and online AI, live system telemetry, voice and desktop actions for Windows.</p></div>`)
  await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(200)
  await p.screenshot({ path: `${out}/${file}` }); await p.close()
}
await page(1600, 440, false, 'banner.png')
await page(1280, 640, true, 'social-preview.png')
await b.close()
