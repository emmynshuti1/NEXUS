// Renders the README screenshots, the banner and the social preview from the running interface with demonstration data.
// Needs `npm run dev`. Usage: node scripts/images.mjs
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from '../tests/visual/fixture.js'
const version = JSON.parse(readFileSync('package.json', 'utf8')).version, url = 'http://localhost:5317', out = 'docs/images'
const b = await chromium.launch({ channel: 'msedge', args: ['--ignore-gpu-blocklist', '--use-angle=d3d11'] })
const open = async (o, w = 1678, h = 937, s = 1) => { const p = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: s }); await p.addInitScript(installFixture, { version, ...o }); await p.goto(url); await p.waitForSelector('.app main'); await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(700); return p }
for (const screen of ['dashboard', 'assistant', 'system', 'activity']) { const p = await open({ screen }); await p.screenshot({ path: `${out}/${screen}.png` }); await p.close() }
{ const p = await open({}); await p.keyboard.press('Control+,'); await p.locator('#st-local').click(); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/local-models.png` }); await p.close() }
{ const p = await open({ settings: { userName: 'Alex', theme: 'light' } }); await p.screenshot({ path: `${out}/light.png` }); await p.close() }
{ const p = await open({ settings: { userName: 'Alex', theme: 'midnight', accent: 'violet' } }); await p.keyboard.press('Control+b'); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/briefing.png` }); await p.close() }
{ const p = await open({ screen: 'dashboard' }, 2397, 1339); await p.screenshot({ path: `${out}/zoomed-out.png` }); await p.close() }
{ const p = await open({}); await p.keyboard.press('Alt+a'); await p.waitForTimeout(300); await p.screenshot({ path: `${out}/cards.png` }); await p.close() }
{ const p = await open({ screen: 'assistant' }); await p.evaluate(() => window.__fire('approval', { id: 7, conversationId: 5, tool: 'click_control', title: 'Press a button or link', risk: 'act', preview: 'Next page\nMicrosoft Edge', reason: 'The result will be sent to Google Gemini.', remember: 'group' })); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/permission.png` }); await p.close() }
{ // the small window for speaking, over a page of plain colour
  const p = await b.newPage({ viewport: { width: 440, height: 330 }, deviceScaleFactor: 2 }); await p.addInitScript(installFixture, { version, settings: { userName: 'Alex' } }); await p.goto(`${url}/?view=talk`); await p.waitForSelector('.talk-win'); await p.evaluate(() => document.fonts.ready)
  await p.fill('.talk-win form input', 'Fill in this form with my address, please.'); await p.keyboard.press('Enter'); await p.waitForTimeout(250)
  await p.evaluate(() => { const id = 500 + window.__calls.findIndex((c) => c[0] === 'chat_send') + 1; window.__fire('chat', { type: 'reset', conversationId: 5, id }); window.__fire('chat', { type: 'tools', conversationId: 5, id, tools: [{ id: 'a', name: 'fill_form', title: 'Fill in a form', detail: '', status: 'running', result: '' }] }) }); await p.waitForTimeout(400); await p.screenshot({ path: `${out}/talk.png` }); await p.close()
}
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
