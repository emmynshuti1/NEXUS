// Interface tests against fixture data: interactions, accessibility (axe) and layout at every supported size.
// Usage: node tests/visual/ui.mjs [--url http://localhost:5317]
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from './fixture.js'
const i = process.argv.indexOf('--url'), url = i > 0 ? process.argv[i + 1] : 'http://localhost:5317'
const axe = readFileSync('node_modules/axe-core/axe.min.js', 'utf8')
const b = await chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'], channel: 'msedge' })
let pass = 0; const bad = []
const ok = (name, v, info = '') => { if (v) pass++; else { bad.push(name); console.log('FAIL', name, info) } }
const open = async (o = {}, viewport = { width: 1678, height: 937 }, deviceScaleFactor = 1) => {
  const c = await b.newContext({ viewport, deviceScaleFactor }), p = await c.newPage()
  p.errors = []
  p.on('pageerror', (e) => p.errors.push(e.message))
  await p.addInitScript(installFixture, o)
  await p.goto(url)
  await p.waitForSelector('.app main')
  return p
}
const calls = (p, n) => p.evaluate((n) => window.__calls.filter((c) => c[0] === n).map((c) => c[1]), n)
const done = async (p) => { ok('no page errors', !p.errors.length, p.errors.join('; ')); await p.context().close() }

{ // navigation, keyboard, search
  const p = await open()
  for (const [k, sel] of [['2', '.ast'], ['3', '.sys'], ['4', '.act'], ['1', '.dash']]) { await p.keyboard.press(`Control+${k}`); ok(`Ctrl+${k}`, await p.locator(sel).isVisible()) }
  await p.keyboard.press('Control+k'); await p.keyboard.type('Code Rev'); await p.waitForTimeout(350)
  ok('search finds a conversation', await p.locator('.palette li', { hasText: 'Code Review' }).first().isVisible())
  await p.keyboard.press('Escape'); ok('Escape closes the dialog', (await p.locator('dialog').count()) === 0)
  for (const label of ['Start New Task', 'Open Calendar', 'System Info', 'Check Updates', 'Clear Data', 'Run Workflow']) { await p.locator('.quick .tile', { hasText: label }).click(); ok(`${label} opens`, await p.locator('dialog[open]').isVisible()); await p.keyboard.press('Escape') }
  await p.locator('.quick .link').click(); ok('View All opens the workspace', await p.getByRole('tablist').isVisible()); await p.keyboard.press('Escape')
  await p.locator('.feed-list button').first().click(); ok('event details', await p.locator('dialog .kv').isVisible()); await p.keyboard.press('Escape')
  await p.locator('.recent li button').nth(1).click(); ok('recent conversation opens', await p.locator('.ast').isVisible())
  await done(p)
}
{ // sending from the dashboard, streaming, stopping
  const p = await open()
  await p.fill('#composer', 'Hello from the dashboard'); await p.keyboard.press('Enter'); await p.waitForSelector('.ast')
  ok('message reaches the core', (await calls(p, 'chat_send'))[0]?.args.text === 'Hello from the dashboard')
  await p.waitForSelector('.msg.streaming'); ok('reply streams', (await p.locator('.msg.streaming').innerText()).includes('Fixture'))
  await p.locator('.send.stop').click(); ok('stop reaches the core', (await calls(p, 'chat_cancel')).length === 1)
  await p.evaluate(() => window.__finish()); await p.waitForSelector('.send:not(.stop)'); ok('input is ready again', true)
  await p.fill('#composer', 'line one'); await p.keyboard.press('Shift+Enter'); await p.keyboard.type('line two'); ok('Shift+Enter adds a line', (await p.inputValue('#composer')).includes('\n'))
  await done(p)
}
{ // assistant controls
  const p = await open({ screen: 'assistant' })
  await p.locator('.msg.bot .more').click(); ok('Show More expands', await p.locator('.md-table').isVisible())
  await p.locator('.msg.bot:not(.hello) .msg-menu').click(); await p.getByRole('menuitem', { name: 'Regenerate' }).click(); ok('regenerate', (await calls(p, 'chat_regenerate')).length === 1)
  await p.locator('.msg.me .msg-menu').click(); await p.getByRole('menuitem', { name: 'Edit and resend' }).click(); await p.fill('.me-edit textarea', 'Edited'); await p.getByRole('button', { name: 'Resend' }).click(); ok('edit and resend', (await calls(p, 'chat_edit'))[0]?.text === 'Edited')
  await p.locator('.pill.model').click(); await p.getByRole('option', { name: /qwen3.5:4b/ }).click(); ok('model switch', (await calls(p, 'settings_set')).some((c) => c.patch.defaultModel === 'qwen3.5:4b'))
  await p.keyboard.press('Control+l'); ok('clear asks first', await p.locator('dialog[open]').isVisible()); ok('nothing cleared yet', !(await calls(p, 'conversation_clear')).length)
  await p.locator('dialog .btn.danger').click(); ok('clear after confirmation', (await calls(p, 'conversation_clear')).length === 1)
  await p.evaluate(() => window.__fire('approval', { id: 7, conversationId: 5, tool: 'open_application', title: 'Open an application', risk: 'act', preview: 'Notepad', reason: '' }))
  await p.waitForSelector('.approval'); ok('the safe choice has the focus', (await p.evaluate(() => document.activeElement.textContent)) === 'Do not allow')
  await p.keyboard.press('Escape'); ok('closing means no', (await calls(p, 'approval_answer'))[0]?.allow === false)
  await done(p)
}
{ // sidebar, activity
  const p = await open({ screen: 'activity' })
  await p.locator('.conv').nth(1).hover(); await p.locator('.conv-more').nth(1).click(); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Enter'); await p.keyboard.type('Renamed'); await p.keyboard.press('Enter')
  await p.waitForTimeout(100); ok('rename by keyboard', (await p.locator('.conv-list').innerText()).includes('Renamed'))
  await p.locator('.conv-more').nth(2).click({ force: true }); await p.getByRole('menuitem', { name: 'Delete' }).click(); await p.locator('dialog .btn.danger').click(); await p.waitForTimeout(100); ok('delete', (await p.locator('.conv').count()) === 4)
  await p.getByRole('button', { name: 'Search and filter' }).click(); await p.locator('.act-filter select').first().selectOption('ai'); await p.waitForTimeout(150); ok('category filter', (await p.locator('.ev').count()) === 1)
  await p.getByRole('button', { name: 'Clear Activity' }).click(); ok('clear activity asks first', !(await calls(p, 'activity_clear')).length); await p.keyboard.press('Escape')
  await done(p)
}
{ // system commands and settings
  const p = await open({ screen: 'system' })
  for (const label of ['System Info', 'Battery', 'Network', 'Process List', 'Disk Usage', 'Temperature']) { await p.locator('.sys-quick .tile', { hasText: label }).click(); ok(`${label} view`, await p.locator('dialog[open] .dialog-body').isVisible()); await p.keyboard.press('Escape') }
  await p.locator('.sys-act select').selectOption('60'); ok('history range', (await calls(p, 'metrics_history')).some((c) => c.minutes === 60))
  await p.keyboard.press('Control+,')
  for (const n of ['General', 'AI Providers', 'Local Models', 'Appearance', 'Voice', 'Privacy and Security', 'System Monitor', 'Keyboard Shortcuts', 'Updates', 'About']) { await p.getByRole('tab', { name: n, exact: true }).click(); await p.waitForTimeout(60); ok(`settings: ${n}`, (await p.locator('.set-body').innerText()).length > 40) }
  await p.getByRole('tab', { name: 'Keyboard Shortcuts' }).click(); await p.locator('.keycap').first().click(); await p.keyboard.press('Control+l'); ok('shortcut conflict is reported', await p.locator('.warn-line').isVisible())
  await done(p)
}
{ const p = await open({ noModel: true, screen: 'assistant', firstRun: true }); ok('welcome on first run', await p.locator('.welcome').isVisible()); await p.getByRole('button', { name: /Use a local model/ }).click(); ok('leads to local models', await p.locator('.recs').isVisible()); await done(p) }

// accessibility
for (const [name, o, act] of [['dashboard', {}], ['assistant', { screen: 'assistant' }], ['system', { screen: 'system' }], ['activity', { screen: 'activity' }], ...['general', 'providers', 'local', 'appearance', 'voice', 'privacy', 'shortcuts', 'about'].map((t) => [`settings-${t}`, {}, (p) => p.evaluate(() => {}).then(() => p.keyboard.press('Control+,')).then(() => p.locator(`#st-${t}`).click())]), ['workspace', {}, (p) => p.locator('.quick .link').click()], ['calendar', {}, (p) => p.locator('.quick .tile').nth(1).click()], ['palette', {}, (p) => p.keyboard.press('Control+k')]]) {
  const p = await open(o); if (act) await act(p); await p.waitForTimeout(250); await p.evaluate(axe)
  const r = await p.evaluate(() => window.axe.run(document, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] }))
  ok(`axe ${name}`, !r.violations.length, r.violations.map((v) => `\n   ${v.id} (${v.impact}) x${v.nodes.length}: ${v.nodes.slice(0, 4).map((n) => `${n.target} ${(n.any[0]?.message ?? '').slice(0, 130)}`).join(' | ')}`).join(''))
  await p.context().close()
}

// layout. Desktop builds zoom by window size, so the page sees window / zoom.
const zoom = (w, h) => Math.min(2.4, Math.max(0.84, Math.min(w / 1678, h / 937)))
const sizes = process.env.SIZES ? JSON.parse(process.env.SIZES) : [[1280, 720], [1366, 768], [1440, 900], [1536, 864], [1600, 900], [1920, 1080], [2560, 1440], [3840, 2160], [3440, 1440], [900, 560]]
const views = process.env.SIZES ? sizes.map(([w, h]) => [w, h, 1]) : [...sizes.map(([w, h]) => [w, h, 1]), ...[1.25, 1.5, 1.75, 2].map((s) => [1920 / s, 1080 / s, s])]
for (const [w, h, s] of views) {
  const z = zoom(w, h), v = { width: Math.round(w / z), height: Math.round(h / z) }
  for (const screen of ['dashboard', 'assistant', 'system', 'activity']) {
    const p = await open({ screen, globe: 'off', empty: v.width % 2 === 1 }, v)
    await p.waitForTimeout(120)
    const r = await p.evaluate(() => {
      const out = [], W = innerWidth, H = innerHeight
      if (document.documentElement.scrollWidth > W + 1) out.push('page overflows')
      const scrolls = (e) => { for (let a = e.parentElement; a; a = a.parentElement) { const c = getComputedStyle(a); if (/auto|scroll/.test(c.overflowY + c.overflowX)) return true } return false }
      const els = [...document.querySelectorAll('button,textarea,input,select,h1,h2')].filter((e) => e.checkVisibility?.({ opacityProperty: true }) && !e.closest('.skip'))
      for (const e of els) { const b = e.getBoundingClientRect(); if (b.width < 1 || scrolls(e)) continue; if (b.left < -2 || b.right > W + 2 || b.top < -2 || b.bottom > H + 2) out.push(`outside: ${e.className || e.tagName} ${Math.round(b.left)},${Math.round(b.top)}-${Math.round(b.right)},${Math.round(b.bottom)}`) }
      // nothing may spill out of its panel
      for (const e of document.querySelectorAll('main .spark, main .gauge, main .chart, main .tile, main .hw-ic, main .stat-ic, main .empty, main .legend, main .recent li, main .feed-list li')) { if (e.closest('.lines')) continue; const q = e.closest('.panel, .timeline'), a = e.getBoundingClientRect(), c = q.getBoundingClientRect(); if (a.width && (a.bottom > c.bottom + 1 || a.right > c.right + 1)) out.push(`spills out: ${e.className} by ${Math.round(Math.max(a.bottom - c.bottom, a.right - c.right))}px`) }
      // from a 1280 x 720 screen upwards every main screen fits without scrolling
      if (W >= 1500 && H >= 850) for (const e of document.querySelectorAll('.app *')) if (!e.matches('.stream,.thread,.conv-list,textarea') && /auto|scroll/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1) out.push(`stray scrollbar: ${e.className || e.tagName} ${e.scrollHeight - e.clientHeight}px`)
      const panels = [...document.querySelectorAll('main .panel, main .timeline, main .composer, .side')].filter((e) => e.checkVisibility() && !e.closest('dialog'))
      for (let i = 0; i < panels.length; i++) for (let j = i + 1; j < panels.length; j++) { const a = panels[i], c = panels[j]; if (a.contains(c) || c.contains(a)) continue; const x = a.getBoundingClientRect(), y = c.getBoundingClientRect(); const ox = Math.min(x.right, y.right) - Math.max(x.left, y.left), oy = Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top); const notch = [a, c].some((q) => q.matches('.timeline')) && [a, c].some((q) => q.matches('.feed')); if (ox > 3 && oy > 3 && !notch) { const sc = scrolls(a) !== scrolls(c); if (!sc) out.push(`overlap: ${a.className} / ${c.className} ${Math.round(ox)}x${Math.round(oy)}`) } }
      for (const e of document.querySelectorAll('.tile-tx,.panel-head h2,.mon-key b,.stat-list b,.meter b,.g-text span,.big-detail,.timeline em')) if (e.checkVisibility() && e.scrollWidth > e.clientWidth + 1 && e.clientWidth) out.push(`cut text: ${e.textContent}`)
      return out
    })
    ok(`layout ${Math.round(w * s)}x${Math.round(h * s)} @${s * 100}% ${screen}`, !r.length, r.slice(0, 5).join(' | '))
    if (process.env.SHOTS) await p.screenshot({ path: `tests/visual/out/size-${Math.round(w)}x${Math.round(h)}-${screen}.png` })
    await p.context().close()
  }
}
await b.close()
console.log(`${pass} passed, ${bad.length} failed`)
process.exitCode = bad.length ? 1 : 0
