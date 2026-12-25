// A restless visitor: presses anything at random and writes down every fault.
// node tests/visual/monkey.mjs [seconds] [first seed]
import { chromium } from 'playwright-core'
import { installFixture } from './fixture.js'
const secs = +(process.argv[2] ?? 60), first = +(process.argv[3] ?? 1), url = 'http://localhost:5317'
const b = await chromium.launch({ channel: 'msedge', args: ['--use-fake-ui-for-media-stream', '--use-fake-device-for-media-stream'] })
const KEYS = ['Escape', 'Escape', 'Tab', 'Enter', 'ArrowDown', 'ArrowUp', 'Control+k', 'Control+1', 'Control+2', 'Control+3', 'Control+4', 'Control+n', 'Control+,', 'Control+m', 'Control+Shift+M', 'Control+\\', 'Control+f', 'Space', 'PageDown', 'End', 'Home', 'Delete', 'Control+=', 'Control+-', 'Control+0', 'F2', 'F1', 'Control+t', 'Control+h', 'Control+Shift+W']
const found = new Map()
async function run(seed) {
  let x = seed * 7919; const rnd = (n) => { x = (x * 1103515245 + 12345) % 2147483648; return x % n }
  const o = [{ files: true, screen: 'assistant' }, {}, { language: 'fr' }, { long: true }, { noModel: true }, { files: true, long: true, screen: 'assistant' }][seed % 6], size = [[1678, 937], [1280, 720], [1000, 700], [1920, 1080]][seed % 4]
  const p = await (await b.newContext({ viewport: { width: size[0], height: size[1] } })).newPage(), trail = []
  const note = (k) => { const key = k.replace(/\d{4,}/g, 'N').slice(0, 260); if (!found.has(key)) { found.set(key, { seed, trail: trail.slice(-7) }); console.log('FAULT', key, '\n   after', trail.slice(-7).join(' | ')) } }
  p.on('pageerror', (e) => note(`error: ${e.message} ${(e.stack ?? '').split('\n').slice(1, 3).join(' ').replace(/http:\/\/localhost:5317/g, '')}`))
  p.on('console', (m) => { if (m.type() === 'error' && !/net::ERR|favicon|status of 404/.test(m.text())) note(`console: ${m.text()}`) })
  await p.addInitScript(installFixture, o); await p.addInitScript(() => window.addEventListener('unhandledrejection', (e) => { console.error('rejection', e.reason?.message ?? JSON.stringify(e.reason)) }))
  await p.goto(url); await p.waitForSelector('.app main'); await p.waitForFunction(() => !document.querySelector('.splash'))
  for (const end = Date.now() + secs * 1000; Date.now() < end;) {
    try {
      const w = rnd(100)
      if (w < 62) {
        const all = await p.evaluate(() => { const top = [...document.querySelectorAll('dialog[open]')].at(-1) ?? document.querySelector('.menu') ?? document.body; return [...top.querySelectorAll('button,input,select,textarea,[role=tab],[role=option],[role=menuitem],a')].flatMap((e, i) => { if (!e.checkVisibility() || e.disabled) return []; const r = e.getBoundingClientRect(); if (!r.width || r.bottom < 0 || r.top > innerHeight) return []; e.dataset.mk = i; return [[r.left + r.width / 2, r.top + r.height / 2, (e.getAttribute('aria-label') || e.title || e.innerText || e.tagName).slice(0, 34).replace(/\s+/g, ' ')]] }) })
        if (all.length) { const [cx, cy, n] = all[rnd(all.length)]; trail.push(`click ${n}`); await p.mouse.click(cx, cy, { button: rnd(20) ? 'left' : 'right' }) }
      } else if (w < 82) { const k = KEYS[rnd(KEYS.length)]; trail.push(k); await p.keyboard.press(k) }
      else if (w < 90) { trail.push('type'); await p.keyboard.type(['hello', '12', '/', 'é"<b>', '   '][rnd(5)]) }
      else if (w < 95) { const a = [rnd(size[0]), rnd(size[1])], z = [rnd(size[0]), rnd(size[1])]; trail.push('drag'); await p.mouse.move(...a); await p.mouse.down(); await p.mouse.move(...z, { steps: 5 }); await p.mouse.up() }
      else if (w < 97) { trail.push('finish'); await p.evaluate(() => window.__finish?.()) }
      else if (w < 98) { const s = [[1678, 937], [900, 640], [1300, 800]][rnd(3)]; trail.push(`size ${s}`); await p.setViewportSize({ width: s[0], height: s[1] }) }
      else { trail.push('event'); await p.evaluate((k) => { [() => window.__fire('halt'), () => window.__fire('speak', 'Hello there. This is a test.'), () => window.__fire('left'), () => window.__fire('visible', false), () => window.__fire('visible', true), () => window.__fire('mouth', 99999)][k]() }, rnd(6)) }
      await p.waitForTimeout(25)
      if (!(await p.locator('.app main').count())) { note('the interface is gone'); await p.screenshot({ path: 'tests/visual/out/monkey.png' }); break }
    } catch (e) { if (/closed|crash/i.test(e.message)) { note(`page: ${e.message.slice(0, 120)}`); break } }
  }
  // Nothing may be left open or stuck.
  for (let i = 0; i < 12; i++) { await p.keyboard.press('Escape').catch(() => {}); await p.waitForTimeout(40) }
  const left = await p.evaluate(() => ({ dialogs: document.querySelectorAll('dialog[open]').length, moving: document.documentElement.dataset.moving, sizing: document.documentElement.dataset.sizing, mic: window.__mic.now })).catch(() => ({}))
  if (left.dialogs || left.moving || left.sizing || left.mic) note(`left behind: ${JSON.stringify(left)}`)
  await p.context().close()
}
await Promise.all(Array.from({ length: 6 }, (_, i) => run(first + i)))
console.log(`${found.size} different faults`); await b.close(); process.exit(found.size ? 1 : 0)
