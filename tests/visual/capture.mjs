// Usage: node tests/visual/capture.mjs [--cdp http://127.0.0.1:9222] [--out dir] [screen...]
// Captures each reference screen with fixture data, from a dev server or from the running desktop application (--cdp).
import { mkdirSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from './fixture.js'
const arg = (n, d) => { const i = process.argv.indexOf(n); return i < 0 ? d : process.argv.splice(i, 2)[1] }
const cdp = arg('--cdp'), out = arg('--out', 'tests/visual/out'), url = arg('--url', 'http://localhost:5317')
const screens = process.argv.slice(2).length ? process.argv.slice(2) : ['dashboard', 'assistant', 'system', 'activity']
mkdirSync(out, { recursive: true })
const b = cdp ? await chromium.connectOverCDP(cdp) : await chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'], channel: 'msedge', args: ['--ignore-gpu-blocklist', '--use-angle=d3d11'] })
for (const s of screens) {
  const page = cdp ? b.contexts()[0].pages()[0] : await b.newPage({ viewport: { width: 1678, height: 937 } })
  page.on('pageerror', (e) => console.log(s, 'PAGE ERROR', e.message))
  page.on('console', (m) => m.type() === 'error' && console.log(s, 'console:', m.text()))
  let session
  if (cdp) {
    session = await page.context().newCDPSession(page)
    await session.send('Emulation.setDeviceMetricsOverride', { width: 1678, height: 937, deviceScaleFactor: 1, mobile: false })
    await session.send('Page.enable') // without this the script below is accepted but never runs
    const { identifier } = await session.send('Page.addScriptToEvaluateOnNewDocument', { source: `(${installFixture})(${JSON.stringify({ screen: s, bridge: '__fixture' })})` })
    // the application may have zoomed itself to fit the real window
    await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('plugin:webview|set_webview_zoom', { value: 1 }).catch(() => {}))
    await page.route('http://ipc.localhost/**', async (route) => {
      const q = route.request()
      const cors = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'access-control-expose-headers': '*' }
      if (q.method() === 'OPTIONS') return route.fulfill({ status: 200, headers: cors })
      const cmd = decodeURIComponent(new URL(q.url()).pathname.slice(1))
      const r = await page.evaluate(async ([c, a]) => (window.__fixture ? { v: await window.__fixture.invoke(c, a) } : null), [cmd, q.postDataJSON() ?? {}]).catch(() => null)
      if (!r) return route.continue().catch(() => {}) // a last request from the page that is being replaced
      const { v } = r
      await route.fulfill({ status: 200, headers: { ...cors, 'tauri-response': 'ok', 'content-type': 'application/json' }, body: JSON.stringify(v ?? null) })
    })
    await page.reload()
    await page.waitForSelector('.app')
    await page.waitForTimeout(900)
    const { data } = await session.send('Page.captureScreenshot', { format: 'png' })
    ;(await import('node:fs')).writeFileSync(`${out}/${s}.png`, Buffer.from(data, 'base64'))
    await page.unroute('http://ipc.localhost/**')
    await session.send('Page.removeScriptToEvaluateOnNewDocument', { identifier })
    continue
  }
  await page.addInitScript(installFixture, { screen: s })
  await page.goto(url)
  await page.waitForSelector('.app')
  await page.evaluate(() => document.fonts.ready)
  await page.waitForTimeout(700)
  await page.screenshot({ path: `${out}/${s}.png` })
  await page.close()
}
await b.close()
