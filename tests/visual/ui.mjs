// Interface tests against fixture data: interactions, accessibility (axe) and layout at every supported size.
// Usage: node tests/visual/ui.mjs [--url http://localhost:5317]
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from './fixture.js'
const i = process.argv.indexOf('--url'), url = i > 0 ? process.argv[i + 1] : 'http://localhost:5317'
const axe = readFileSync('node_modules/axe-core/axe.min.js', 'utf8')
const b = await chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'], channel: 'msedge', args: ['--use-fake-ui-for-media-stream', '--use-fake-device-for-media-stream'] })
let pass = 0; const bad = [], part = (n) => !process.env.ONLY || process.env.ONLY === n
const ok = (name, v, info = '') => { if (v) pass++; else { bad.push(name); console.log('FAIL', name, info) } }
/** Pages are independent, so several are checked at the same time. */
const pool = async (list, f, n = 6) => { const l = [...list]; await Promise.all(Array.from({ length: n }, async () => { while (l.length) await f(l.shift()) })) }
const open = async (o = {}, viewport = { width: 1678, height: 937 }, deviceScaleFactor = 1) => {
  const c = await b.newContext({ viewport, deviceScaleFactor }), p = await c.newPage()
  p.errors = []
  p.on('pageerror', (e) => p.errors.push(e.message))
  await p.addInitScript(installFixture, o)
  await p.goto(url, { timeout: 90_000 })
  await p.waitForSelector('.app main')
  // Clicks and keys wait behind the opening screen, for a person as well.
  await p.waitForFunction(() => !document.querySelector('.splash'))
  // Until the fonts are there, texts are measured in another one.
  await p.evaluate(() => document.fonts.ready.then(() => {}))
  return p
}
const calls = (p, n) => p.evaluate((n) => window.__calls.filter((c) => c[0] === n).map((c) => c[1]), n)
/** A microphone into which somebody speaks for a second each time it is opened. */
const someoneSpeaks = (p) => p.evaluate(() => { navigator.mediaDevices.getUserMedia = async () => { const c = new AudioContext(), o = c.createOscillator(), g = c.createGain(), d = c.createMediaStreamDestination(); g.gain.value = 0.5; o.connect(g).connect(d); o.start(); setTimeout(() => { g.gain.value = 0 }, 1000); return d.stream } })
const done = async (p) => { ok('no page errors', !p.errors.length, p.errors.join('; ')); await p.context().close() }

if (part('use')) { // navigation, keyboard, search
  const p = await open()
  for (const [k, sel] of [['2', '.ast'], ['3', '.sys'], ['4', '.act'], ['1', '.dash']]) { await p.keyboard.press(`Control+${k}`); ok(`Ctrl+${k}`, await p.locator(sel).isVisible()) }
  await p.keyboard.press('Control+k'); await p.keyboard.type('Code Rev'); await p.waitForTimeout(350)
  ok('search finds a conversation', await p.locator('.palette li', { hasText: 'Code Review' }).first().isVisible())
  ok('the first typed letter is not lost', (await p.inputValue('.search.big input')) === 'Code Rev')
  await p.keyboard.press('Escape'); ok('Escape closes the dialog', (await p.locator('dialog').count()) === 0)
  for (const label of ['Start New Task', 'Open Calendar', 'System Info', 'Check Updates', 'Clear Data', 'Run Workflow']) { await p.locator('.quick .tile', { hasText: label }).click(); ok(`${label} opens`, await p.locator('dialog[open]').isVisible()); await p.keyboard.press('Escape') }
  await p.locator('#global-search').focus(); await p.keyboard.type('n'); await p.waitForSelector('.search.big'); ok('typing in the header field opens the search with that letter', (await p.inputValue('.search.big input')) === 'n'); await p.keyboard.press('Escape')
  await p.locator('.quick .link').click(); ok('View All opens the workspace', await p.getByRole('tablist').isVisible()); await p.keyboard.press('Escape')
  await p.locator('.feed-list button').first().click(); ok('event details', await p.locator('dialog .kv').isVisible()); await p.keyboard.press('Escape')
  await p.locator('.recent li button').nth(1).click(); ok('recent conversation opens', await p.locator('.ast').isVisible())
  await done(p)
}
if (part('use')) { // sending from the dashboard, streaming, stopping
  const p = await open({ settings: { speakReplies: false } })
  await p.fill('#composer', 'Hello from the dashboard'); await p.keyboard.press('Enter'); await p.waitForSelector('.ast')
  ok('message reaches the core', (await calls(p, 'chat_send'))[0]?.args.text === 'Hello from the dashboard')
  await p.waitForSelector('.msg.streaming'); ok('reply streams', (await p.locator('.msg.streaming').innerText()).includes('Fixture'))
  await p.locator('.send.stop').click(); ok('stop reaches the core', (await calls(p, 'chat_cancel')).length === 1)
  await p.evaluate(() => window.__finish()); await p.waitForSelector('.send:not(.stop)'); ok('input is ready again', true)
  await p.fill('#composer', 'line one'); await p.keyboard.press('Shift+Enter'); await p.keyboard.type('line two'); ok('Shift+Enter adds a line', (await p.inputValue('#composer')).includes('\n'))
  await done(p)
}
if (part('use')) { // assistant controls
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
if (part('use')) { // sidebar, activity
  const p = await open({ screen: 'activity' })
  await p.locator('.conv').nth(1).hover(); await p.locator('.conv-more').nth(1).click(); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Enter'); await p.keyboard.type('Renamed'); await p.keyboard.press('Enter')
  await p.waitForTimeout(100); ok('rename by keyboard', (await p.locator('.conv-list').innerText()).includes('Renamed'))
  await p.locator('.conv-more').nth(2).click({ force: true }); await p.getByRole('menuitem', { name: 'Delete' }).click(); await p.locator('dialog .btn.danger').click(); await p.waitForTimeout(100); ok('delete', (await p.locator('.conv').count()) === 4)
  await p.getByRole('button', { name: 'Search and filter' }).click(); await p.locator('.act-filter select').first().selectOption('ai'); await p.waitForTimeout(150); ok('category filter', (await p.locator('.ev').count()) === 1)
  await p.getByRole('button', { name: 'Clear Activity' }).click(); ok('clear activity asks first', !(await calls(p, 'activity_clear')).length); await p.keyboard.press('Escape')
  await done(p)
}
if (part('use')) { // system commands and settings
  const p = await open({ screen: 'system' })
  for (const label of ['System Info', 'Battery', 'Network', 'Process List', 'Disk Usage', 'Temperature']) { await p.locator('.sys-quick .tile', { hasText: label }).click(); ok(`${label} view`, await p.locator('dialog[open] .dialog-body').isVisible()); await p.keyboard.press('Escape') }
  await p.locator('.sys-act select').selectOption('60'); ok('history range', (await calls(p, 'metrics_history')).some((c) => c.minutes === 60))
  await p.keyboard.press('Control+,')
  for (const n of ['General', 'AI Providers', 'Local Models', 'Appearance', 'Cards', 'Accessibility', 'Voice', 'Privacy and Security', 'System Monitor', 'Keyboard Shortcuts', 'Updates', 'About']) { await p.getByRole('tab', { name: n, exact: true }).click(); await p.waitForTimeout(60); ok(`settings: ${n}`, (await p.locator('.set-body').innerText()).length > 40) }
  await p.getByRole('tab', { name: 'Keyboard Shortcuts' }).click(); await p.locator('.keycap').first().click(); await p.keyboard.press('Control+l'); ok('shortcut conflict is reported', await p.locator('.warn-line').isVisible())
  await done(p)
}
if (part('use')) { // first run: guide, tour, settings
  const p = await open({ noModel: true, screen: 'assistant', firstRun: true }); ok('guide on first run', await p.locator('.guide').isVisible())
  await p.getByLabel('Your name').fill('Alex'); await p.waitForTimeout(500); ok('name is saved while typing', (await calls(p, 'settings_set')).some((c) => c.patch.userName === 'Alex'))
  await p.getByRole('button', { name: 'Next' }).click(); ok('the guide offers both ways', await p.locator('.su-way').count() === 2); await p.getByRole('button', { name: /Install for me/ }).click(); ok('one press installs a model', (await calls(p, 'engine_install'))[0]?.model === 'qwen3.5-2b'); ok('and shows how far it is', (await p.locator('.su-prog').innerText()).includes('420 MB / 1.3 GB')); for (let i = 0; i < 3; i++) await p.getByRole('button', { name: 'Next' }).click()
  await p.getByRole('button', { name: 'Take the tour' }).click(); ok('tour starts', await p.locator('.tour-card').isVisible()); let n = 0; while (await p.locator('.tour-card').count() && n++ < 12) await p.locator('.tour-card .primary').click()
  ok('tour visits the interface and ends', n >= 6); ok('then the setup is offered again', await p.locator('dialog .setup').isVisible()); ok('the guide is not shown again', (await calls(p, 'settings_set')).some((c) => c.patch.firstRunDone))
  await done(p)
}
if (part('use')) { // opening screen and news
  const p = await b.newContext({ viewport: { width: 1678, height: 937 } }).then((c) => c.newPage()); p.errors = []; p.on('pageerror', (e) => p.errors.push(e.message))
  await p.addInitScript(installFixture, { splash: true, settings: { animations: true, reducedMotion: 'off', seenVersion: '' } }); await p.goto(url); await p.waitForSelector('.splash'); ok('opening screen', true)
  // Counted from the moment everything is loaded, so that a slow computer does not fail the test.
  await p.waitForSelector('.app main', { state: 'attached' }); const t0 = Date.now(); await p.waitForSelector('.splash', { state: 'detached' }); ok('opening screen is short', Date.now() - t0 < 3500, `${Date.now() - t0} ms`); await p.waitForSelector('.news'); ok('news after an update', true); await p.keyboard.press('Escape'); await done(p)
}
const PIC = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg=='
if (part('use')) { // name and picture everywhere, at once
  const p = await open({ screen: 'assistant', pick: PIC }); ok('without a name it says YOU', (await p.locator('.me header b').innerText()) === 'YOU')
  await p.keyboard.press('Control+,'); await p.locator('#st-general').click(); await p.getByLabel('Your name').fill('Alex'); await p.waitForTimeout(500)
  await p.locator('.profile-pic').click(); await p.waitForSelector('.crop-view img'); await p.getByRole('button', { name: 'Use this picture' }).click(); await p.waitForSelector('.head-me img')
  ok('a small picture is stored', (await calls(p, 'avatar_set'))[0].data.startsWith('data:image/webp')); await p.keyboard.press('Control+2')
  ok('name in the conversation', (await p.locator('.me header b').innerText()) === 'Alex'); ok('picture in the conversation', await p.locator('.me-ic img').isVisible()); ok('greeting uses the name', (await p.locator('.hello').innerText()).includes('Alex'))
  await p.keyboard.press('Control+4'); ok('name and picture in the activity', (await p.locator('.ev.user').first().innerText()).includes('Alex') && (await p.locator('.ev.user img').count()) > 0); await p.keyboard.press('Control+1'); ok('name on the dashboard', (await p.locator('#hero-h').innerText()).includes('Alex'))
  await p.evaluate(() => window.__fire('settings', { ...window.__calls.length && {}, userName: 'Other', language: 'en', shortcuts: {}, quickCommands: [], cloudVoices: {}, theme: 'dark', accent: 'blue', accentHue: 0, reducedMotion: 'on', glow: 1, textScale: 1, lineSpacing: 1, uiScale: 1 })); await p.keyboard.press('Control+2'); await p.waitForTimeout(80)
  ok('a change from another window arrives', (await p.locator('.head-me').getAttribute('aria-label')).includes('Other')); await done(p)
}
if (part('use') || part('new15')) { // folders as projects, private from the first moment, settings that are stored when leaving by a key
  const p = await open({ screen: 'assistant', settings: { speakReplies: false } })
  await p.evaluate(() => { const i = window.__TAURI_INTERNALS__, old = i.invoke; i.invoke = async (c, a, o) => { if (c === 'ai_status') await new Promise((r) => setTimeout(r, 700)); return old(c, a, o) } })
  await p.keyboard.press('Control+Shift+N'); await p.fill('#composer', 'A secret'); await p.keyboard.press('Enter'); await p.waitForTimeout(150); ok('a quick first message is private as well', (await calls(p, 'chat_send')).at(-1)?.args.private === true, await calls(p, 'chat_send')); await p.evaluate(() => window.__finish()); await p.waitForTimeout(800)
  await p.locator('.conv').nth(1).hover(); await p.locator('.conv-more').nth(1).click(); await p.getByRole('menuitem', { name: 'Move to folder' }).click(); await p.fill('dialog input', 'Thesis'); await p.keyboard.press('Enter'); await p.waitForSelector('.conv-folder'); await p.locator('.conv-folder').hover(); await p.locator('.conv-folder [aria-label^="Name and instructions"]').click(); await p.fill('dialog textarea', 'Answer in French.'); await p.getByRole('button', { name: 'Save' }).click(); await p.waitForTimeout(150)
  ok('a folder keeps what NEXUS should know in it', (await calls(p, 'settings_set')).some((c) => c.patch.folderNotes?.Thesis === 'Answer in French.'), await calls(p, 'settings_set')); await p.locator('.conv-folder').hover(); await p.locator('.conv-folder [aria-label^="New conversation in"]').click(); ok('the new conversation says where it begins', /begins in the folder “Thesis”/.test(await p.locator('.thread').innerText())); await p.fill('#composer', 'First'); await p.keyboard.press('Enter'); await p.waitForTimeout(150); ok('and is sent into that folder', (await calls(p, 'chat_send')).at(-1)?.args.folder === 'Thesis'); await p.evaluate(() => window.__finish())
  const n = await p.locator('.conv').count(); await p.locator('.conv-fold').click(); ok('a folder can be folded', (await p.locator('.conv').count()) < n); await p.locator('.conv-fold').click()
  await p.keyboard.press('Control+,'); await p.getByRole('tab', { name: /Voice/ }).click().catch(() => {}); const w = p.locator('textarea[aria-label="Names and words NEXUS should know"]'); if (!(await w.count())) await p.evaluate(() => [...document.querySelectorAll('.set-nav button, [role=tab]')].find((x) => /^Voice/.test(x.innerText.trim()))?.click()); await w.fill('Uwimana'); await p.keyboard.press('Control+1'); await p.waitForTimeout(100); ok('what was typed is stored when a key leaves the page', (await calls(p, 'settings_set')).some((c) => c.patch.ownWords === 'Uwimana')); await done(p)
}
if (part('size')) { // cards, rows, columns and free cards change their size at their edges
  const p = await open(); const box = async (sel) => { const r = await p.locator(sel).first().boundingBox(); return r }, stored = async () => (await calls(p, 'settings_set')).filter((c) => 'layout' in c.patch).at(-1)?.patch.layout
  const drag = async (from, to, before) => { await p.mouse.move(from[0] - 1, from[1] - 1); await p.mouse.move(...from); await p.waitForTimeout(40); const line = await p.locator('.size-line').count(); await p.mouse.down(); await p.mouse.move(...to, { steps: 8 }); if (before) await before(); await p.mouse.up(); await p.waitForTimeout(120); return line }
  const cut = () => p.evaluate(() => [...document.querySelectorAll('.board [data-card]')].flatMap((c) => { const r = c.getBoundingClientRect(); return [...c.querySelectorAll('h2,b,small,.panel-head')].filter((x) => x.checkVisibility() && x.getBoundingClientRect().right > r.right + 1.5).map((x) => `${c.dataset.card}: ${x.textContent.slice(0, 30)}`) }))
  const arrange = (what) => p.evaluate((detail) => window.dispatchEvent(new CustomEvent('nexus-arrange', { detail })), what)
  let a = await box('[data-card="monitor"]'), q = await box('[data-card="quick"]')
  const line = await drag([(a.x + a.width + q.x) / 2, a.y + 60], [(a.x + a.width + q.x) / 2 + 60, a.y + 80]); ok('a line shows where a size can be changed', line === 1)
  let a2 = await box('[data-card="monitor"]'), q2 = await box('[data-card="quick"]'); ok('a card grows and its neighbour makes room', Math.abs(a2.width - a.width - 60) < 6 && Math.abs(q.width - q2.width - 60) < 6 && Math.abs(q2.x + q2.width - q.x - q.width) < 4, [a, a2, q, q2]); ok('it is stored', (await stored())?.sizes?.monitor?.w > 400, await stored()); ok('nothing is cut off', !(await cut()).length, await cut())
  await drag([(a2.x + a2.width + q2.x) / 2, a2.y + 60], [1600, a2.y + 80]); q2 = await box('[data-card="quick"]'); ok('a card never gets too narrow to be read', q2.width >= 325, q2); ok('and nothing is cut off then', !(await cut()).length, await cut())
  await p.getByRole('button', { name: 'Undo' }).last().click(); await p.waitForTimeout(100); a = await box('[data-card="monitor"]'); ok('undo brings the last size back', Math.abs(a.width - a2.width) < 3, [a, a2])
  const c = await box('[data-card="cpu"]'); await drag([c.x + 70, (c.y + c.height + a.y) / 2], [c.x + 70, (c.y + c.height + a.y) / 2 + 160]); const c2 = await box('[data-card="cpu"]'), t2 = await box('[data-card="timeline"]'); ok('a row becomes taller', c2.height > c.height + 100 && Math.abs(c2.height - t2.height) < 30, [c, c2, t2]); await p.screenshot({ path: 'tests/visual/out/sized.png' }); ok('and the page scrolls when there is no room', await p.evaluate(() => { const g = document.querySelector('.dash-grid'); return g.scrollHeight > g.clientHeight }))
  const at = await stored(); await drag([c2.x + 70, c2.y + c2.height + 7], [c2.x + 70, c2.y + 40], async () => { await p.keyboard.press('Escape') }); ok('Esc cancels', JSON.stringify(await stored()) === JSON.stringify(at) && Math.abs((await box('[data-card="cpu"]')).height - c2.height) < 3)
  await p.mouse.dblclick(c2.x + 70, c2.y + c2.height + 7); await p.waitForTimeout(120); ok('a double click brings the usual height back', (await box('[data-card="cpu"]')).height < c2.height - 80)
  { const m = p.locator('[data-card="recent"] .card-menu'); await p.locator('[data-card="recent"]').hover(); await m.click(); const w = (await box('[data-card="recent"]')).width; await p.getByRole('menuitem', { name: 'Larger' }).click(); await p.waitForTimeout(120); ok('the menu makes a card larger without a mouse', (await box('[data-card="recent"]')).width > w + 20) }
  { await p.locator('[data-card="notes"], [data-card="recent"]').first().hover(); await p.locator('[data-card="recent"] .card-menu').click(); await p.getByRole('menuitem', { name: 'Place it freely' }).click(); await p.waitForTimeout(150); const f = await box('.float-card'); await drag([f.x + 1, f.y + f.height / 2], [f.x - 80, f.y + f.height / 2 + 5]); const g = await box('.float-card'); ok('a free card grows at its left edge', Math.abs(f.x - g.x - 81) < 6 && Math.abs(g.x + g.width - f.x - f.width) < 3, [f, g]); await drag([g.x + g.width / 2, g.y + 1], [g.x + g.width / 2, g.y + 61]); const h = await box('.float-card'); ok('and at its top', Math.abs(h.y - g.y - 60) < 6, [g, h]) }
  await p.keyboard.press('Control+2'); const s = await box('.ast-side'), m = await box('.ast-main'); await drag([(m.x + m.width + s.x) / 2, 400], [(m.x + m.width + s.x) / 2 - 150, 400]); const s2 = await box('.ast-side'); ok('the column beside the conversation gets wider', Math.abs(s2.width - s.width - 150) < 8, [s, s2]); await drag([s2.x - 8, 400], [100, 400]); ok('but the conversation keeps its room', (await box('.ast-main')).width >= 530, await box('.ast-main')); ok('nothing is cut off there', !(await cut()).length, await cut())
  const k = await box('[data-card="core"]'); await drag([k.x + 60, k.y + k.height + 5], [k.x + 60, k.y + k.height + 65]); ok('cards of the column change their height', Math.abs((await box('[data-card="core"]')).height - k.height - 60) < 8, [k, await box('[data-card="core"]')])
  await p.keyboard.press('Control+3'); const i1 = await box('[data-card="info"]'), h1 = await box('[data-card="history"]'); await drag([(h1.x + h1.width + i1.x) / 2, h1.y + 50], [(h1.x + h1.width + i1.x) / 2 - 70, h1.y + 50]); ok('the system page as well', (await box('[data-card="info"]')).width > i1.width + 50, [i1, await box('[data-card="info"]')])
  await arrange('reset'); await p.waitForTimeout(150); ok('everything goes back to its place', Math.abs((await box('[data-card="info"]')).width - i1.width) < 3)
  await p.keyboard.press('Control+1'); await arrange('sidebar_free'); await p.waitForTimeout(150); const b1 = await box('.side'); await drag([b1.x + b1.width - 1, b1.y + 200], [b1.x + b1.width + 70, b1.y + 210]); await drag([b1.x + 100, b1.y + b1.height - 1], [b1.x + 100, b1.y + b1.height - 81]); const b2 = await box('.side'); ok('a free sidebar changes its size at its edges', Math.abs(b2.width - b1.width - 71) < 6 && Math.abs(b1.height - b2.height - 80) < 6, [b1, b2]); await done(p)
}
if (part('ears')) { // one microphone and one voice: what went wrong until 1.4.0
  const stage = `window.__tracks = []; window.__on = 0; window.__most = 0; window.__delay = 0; window.__sound = 'silent'
    navigator.mediaDevices.getUserMedia = async () => { await new Promise((r) => setTimeout(r, window.__delay)); const c = new AudioContext(), o = c.createOscillator(), g = c.createGain(), d = c.createMediaStreamDestination(); g.gain.value = 0; o.connect(g).connect(d); o.start(); const beat = setInterval(() => { g.gain.value = window.__sound === 'talks' && performance.now() % 1600 < 600 ? 0.5 : 0 }, 40); const [x] = d.stream.getTracks(), stop = x.stop.bind(x); x.stop = () => { clearInterval(beat); stop() }; window.__tracks.push(x); return d.stream }
    window.__live = () => window.__tracks.filter((x) => x.readyState === 'live').length
    window.Audio = class { constructor() { this.duration = 1; this.currentTime = 0 } play() { this.on = true; window.__on++; window.__most = Math.max(window.__most, window.__on); window.__played = (window.__played ?? 0) + 1; this.h = setTimeout(() => { this.off(); this.onended?.() }, 350); return Promise.resolve() } off() { if (this.on) { this.on = false; window.__on-- } } pause() { clearTimeout(this.h); this.off() } }`
  const patch = (p, f) => p.evaluate(`(() => { const i = window.__TAURI_INTERNALS__, old = i.invoke; i.invoke = async (c, a, o) => { const f = ${f}; const r = await f(c, a); return r === undefined ? old(c, a, o) : r } })()`)
  const live = (p) => p.evaluate(() => window.__live()), wait = (p, n) => p.waitForFunction((n) => window.__live() === n, n, { timeout: 4000 }).then(() => true, () => false)
  { // started, closed and started again before the microphone was ready
    const p = await open({ hears: 'Google Gemini', settings: { speakReplies: false } }); await p.evaluate(stage); await p.evaluate(() => { window.__delay = 1500 })
    for (let k = 0; k < 5; k++) { await p.keyboard.press('Control+Shift+M'); await p.waitForTimeout(90) }
    await p.waitForSelector('.talk.listening'); ok('while it opens nobody claims to listen', /One moment|Opening|opened/.test(await p.locator('.talk').innerText()), await p.locator('.talk').innerText())
    await p.waitForTimeout(2600); ok('pressed five times, one microphone is open', (await live(p)) === 1, await live(p))
    await p.keyboard.press('Escape'); ok('Escape closes it', await wait(p, 0), await live(p)); await p.waitForTimeout(900); ok('and it stays closed', (await live(p)) === 0 && (await p.evaluate(() => window.__mic.now)) === null)
    await p.keyboard.press('Control+m'); await p.waitForTimeout(60); await p.keyboard.press('Control+m'); await p.waitForTimeout(2200); ok('a second press while it opens leaves no microphone behind', (await live(p)) === 0, await live(p))
    await p.evaluate(() => { window.__delay = 0 }); await p.keyboard.press('Control+m'); ok('it opens', await wait(p, 1)); await p.evaluate(() => window.__fire('left')); ok('a window that is closed takes its microphone along', await wait(p, 0))
    await p.keyboard.press('Control+m'); await wait(p, 1); await p.evaluate(() => { window.__mic.now = { id: 9999, window: 'talk', kind: 'talk' }; window.__fire('mic', window.__mic.now) }); ok('it lets go when another window listens', await wait(p, 0)); ok('and says where the microphone is', /small window/.test(await p.locator('.mic-banner').innerText()))
    ok('nothing was written by itself', (await p.inputValue('#composer')) === '' && !(await calls(p, 'chat_send')).length); await done(p)
  }
  { // nobody speaks, or only noise
    const p = await open({ hears: 'Google Gemini', settings: { speakReplies: false } }); await p.evaluate(stage); await p.evaluate(() => { window.__fast = 12 })
    await p.keyboard.press('Control+Shift+M'); await p.waitForSelector('.talk.listening'); await p.waitForSelector('.talk', { state: 'detached', timeout: 9000 }); ok('without a voice the conversation ends and closes the microphone', await wait(p, 0))
    await p.keyboard.press('Control+m'); await p.waitForFunction(() => /Nobody spoke/.test(document.querySelector('.toasts')?.innerText ?? ''), null, { timeout: 9000 }); ok('so does the microphone button, and it says why', await wait(p, 0))
    await p.evaluate(() => { window.__fast = 1; window.__sound = 'talks' }); await patch(p, "(c) => { if (c === 'mic_words') { window.__asked = (window.__asked ?? 0) + 1; return '' } }")
    await p.keyboard.press('Control+Shift+M'); await p.waitForSelector('.talk'); await p.waitForSelector('.talk', { state: 'detached', timeout: 20_000 }); ok('noise is never sent, and does not keep the microphone open for ever', !(await calls(p, 'chat_send')).length && (await p.evaluate(() => window.__asked)) === 4 && (await live(p)) === 0, await p.evaluate(() => window.__asked)); await done(p)
  }
  { // tones: one window, and never into a voice
    const p = await open({ hears: 'Google Gemini', settings: { speakReplies: false, sounds: true } }); await p.evaluate(() => { window.__tones = 0; const f = OscillatorNode.prototype.start; OscillatorNode.prototype.start = function (...a) { window.__tones++; return f.apply(this, a) } })
    const ask = async (q) => { await p.fill('#composer', q); await p.keyboard.press('Enter'); await p.waitForTimeout(200); await p.evaluate(() => { window.__tones = 0; window.__finish() }); await p.waitForTimeout(200); return p.evaluate(() => window.__tones) }
    ok('a finished reply has its tone', (await ask('One')) === 2); const other = await p.evaluate(() => { window.__tones = 0; window.__fire('chat', { type: 'done', conversationId: 5, message: { id: 98765, status: 'ok', content: 'x', tools: [], attachments: [], conversationId: 5 } }); return window.__tones }); ok('a reply to another window has none here', other === 0, other)
    await p.locator('.voice-box .switch').first().click(); ok('and none when it is read aloud', (await ask('Two')) === 0); await done(p)
  }
  { // one voice
    const p = await open({ hears: 'Google Gemini', settings: { speakReplies: true, ttsEngine: 'gemini-1' } }); await p.evaluate(stage); await patch(p, "(c, a) => { if (c === 'speech_order') return [{ id: 'gemini-1', name: 'G' }]; if (c === 'speech_say') { (window.__say ??= []).push(a.text); return new ArrayBuffer(500) } }")
    await p.keyboard.press('Control+2'); await p.fill('#composer', 'Say it'); await p.keyboard.press('Enter'); await p.waitForSelector('.msg.streaming')
    await p.evaluate(() => { window.__fire('speak', 'The weather is fine and warm today.'); setTimeout(() => window.__fire('speak', 'Second remark of the action.'), 20) }); await p.waitForTimeout(900)
    await p.evaluate(() => { const id = window.__calls.filter((c) => c[0] === 'chat_send').length; void id; window.__finish() }); await p.waitForTimeout(1600)
    ok('an action and the answer are said one after the other', (await p.evaluate(() => window.__most)) === 1 && (await p.evaluate(() => window.__say.length)) >= 3, await p.evaluate(() => [window.__most, window.__say]))
    await p.evaluate(() => { window.__say = []; window.__fire('speak', 'A long text. '.repeat(30)) }); await p.waitForFunction(() => window.__on === 1); await p.evaluate(() => window.__fire('mouth', 777)); await p.waitForTimeout(60); ok('when another window speaks, this one is silent', (await p.evaluate(() => window.__on)) === 0); const n = await p.evaluate(() => window.__say.length); await p.waitForTimeout(700); ok('and stays silent', (await p.evaluate(() => window.__say.length)) === n)
    await p.evaluate(() => { window.__mic.now = { id: 5000, window: 'talk', kind: 'talk' }; window.__fire('mic', window.__mic.now); window.__played = 0; window.__fire('speak', 'Nobody should hear this.') }); await p.waitForTimeout(500); ok('NEXUS does not speak into the microphone of the user', (await p.evaluate(() => window.__played)) === 0); await done(p)
  }
  { // the small window: dictating, closed at the worst moment
    const c = await b.newContext({ viewport: { width: 330, height: 150 } }), p = await c.newPage(); p.errors = []; p.on('pageerror', (e) => p.errors.push(e.message)); await p.addInitScript(installFixture, { hears: 'Google Gemini' }); await p.goto(`${url}/?view=talk`); await p.waitForSelector('.talk-win'); await p.evaluate(stage)
    await p.evaluate(() => { window.__delay = 500; window.__sound = 'talks'; window.__fire('run-command', 'dictateAnywhere') }); await p.waitForTimeout(200); await p.locator('.talk-win [aria-label="Close"]').click(); await p.waitForTimeout(1800); ok('closed while dictation begins: no microphone, no words', (await live(p)) === 0 && !(await calls(p, 'dictated')).length, [await live(p), await calls(p, 'dictated')])
    await patch(p, "async (c) => { if (c === 'mic_words') { await new Promise((r) => setTimeout(r, 700)); return 'Late words' } }"); await p.evaluate(() => { window.__delay = 0; window.__fire('run-command', 'dictateAnywhere') }); await p.waitForFunction(() => window.__mic.part > 0, null, { timeout: 9000 }); await p.locator('.talk-win [aria-label="Close"]').click(); await p.waitForTimeout(1500); ok('words that arrive after closing are not written anywhere', (await live(p)) === 0 && !(await calls(p, 'dictated')).length)
    await p.evaluate(() => { window.__sound = 'silent'; window.__fire('run-command', 'conversationMode') }); await p.waitForSelector('.talk-win.listening'); await wait(p, 1); await p.locator('#talk-orb').click(); ok('the round button closes a microphone that hears nothing', await wait(p, 0)); await p.waitForTimeout(900); ok('and the window stays for typing', !(await calls(p, 'window_action')).slice(-1).some((x) => x.action === 'hide') || (await p.locator('.talk-win.off').count()) === 1)
    await p.locator('#talk-orb').click(); await wait(p, 1); await p.locator('.talk-win [aria-label="Close"]').click(); ok('closing the window closes the microphone', await wait(p, 0)); await done(p)
  }
  { // the test in Settings, and the voices for this computer
    const p = await open({ hears: 'Google Gemini', packs: true }); await p.evaluate(stage); await p.keyboard.press('Alt+Shift+V'); const row = p.locator('.set-row', { hasText: 'Try the microphone' }); await p.evaluate(() => { window.__sound = 'talks' }); await row.getByRole('button').click(); await p.waitForFunction(() => /What is on my list/.test(document.querySelector('main').innerText), null, { timeout: 9000 }); ok('Settings show what the microphone hears, and send nothing', !(await calls(p, 'chat_send')).length)
    await p.locator('.set-row', { hasText: 'Natural voices on this computer' }).last().getByRole('button', { name: 'Listen' }).click(); await p.waitForTimeout(300); const say = (await calls(p, 'speech_say')).at(-1); ok('a downloaded voice can be heard', say?.engine === 'here' && say.lang === 'en', say); await done(p)
  }
}
if (part('use')) { // voice: assistant switch, online speech, conversation
  const p = await open({ screen: 'assistant', hears: 'Google Gemini', settings: { speakReplies: false, autoSend: false } })
  await p.evaluate(() => {
    window.__played = 0
    window.Audio = class { constructor() { this.playbackRate = 1 } play() { window.__played++; setTimeout(() => this.onended?.(), window.__len ?? 30); return Promise.resolve() } pause() {} }
    const i = window.__TAURI_INTERNALS__, old = i.invoke
    i.invoke = async (c, a, o) => { if (c === 'speech_say') { window.__calls.push([c, a]); return new ArrayBuffer(500) } if (c === 'mic_words') return 'What is on my list?'; return old(c, a, o) }
  })
  const sw = p.locator('.composer.assistant .switch'); await sw.click(); ok('voice can be switched on in the assistant', (await calls(p, 'settings_set')).some((c) => c.patch.speakReplies === true) && (await sw.getAttribute('aria-checked')) === 'true')
  await p.keyboard.press('Control+Shift+R'); await p.waitForFunction(() => window.__played > 1); ok('the reply is spoken online in pieces', (await calls(p, 'speech_say')).length > 1); await p.keyboard.press('Control+Shift+R')
  await someoneSpeaks(p); await p.keyboard.press('Control+Shift+M'); await p.waitForSelector('.talk-orb.hears'); await p.locator('.talk-orb').click(); await p.waitForFunction(() => window.__calls.some((c) => c[0] === 'chat_send')); ok('a spoken question is sent', (await calls(p, 'chat_send'))[0].args.text === 'What is on my list?')
  await p.waitForTimeout(60); await p.evaluate(() => { window.__len = 700; window.__finish() }); await p.waitForSelector('.talk.speaking'); ok('the answer is spoken', true); await p.waitForSelector('.talk.listening'); ok('then it listens again', true); await p.keyboard.press('Escape'); ok('Escape ends the conversation', (await p.locator('.talk').count()) === 0)
  await done(p)
}
if (part('use')) { // a reply that is complete before its new conversation has opened
  const p = await open({ screen: 'assistant', instant: true, settings: { speakReplies: true } }); await p.evaluate(() => { window.__seen = []; window.addEventListener('nexus-reply', (e) => window.__seen.push(e.detail.content)) })
  await p.keyboard.press('Control+n'); await p.waitForTimeout(80); await p.fill('#composer', 'Fast'); await p.keyboard.press('Enter'); await p.waitForTimeout(150); ok('a very quick reply is still announced and spoken', (await p.evaluate(() => window.__seen)).join() === 'Quick reply.' && (await calls(p, 'speech_say')).length === 1); await done(p)
}
if (part('use')) { // slash commands, find, private chat, stars, follow-ups
  const p = await open({ screen: 'assistant', suggestions: true })
  await p.fill('#composer', '/rem'); ok('commands after a slash', (await p.locator('.slash li').count()) === 2); await p.keyboard.press('Enter'); ok('Enter chooses instead of sending', (await p.inputValue('#composer')).startsWith('/remind') && !(await calls(p, 'chat_send')).length); await p.fill('#composer', '')
  await p.keyboard.press('Control+f'); await p.keyboard.type('python'); await p.waitForTimeout(100); ok('find marks a message', (await p.locator('.found').count()) === 1 && (await p.locator('.find small').innerText()) === '1 / 2'); await p.keyboard.press('Escape'); ok('find closes', !(await p.locator('.find').count()))
  await p.locator('.msg.bot:not(.hello) .msg-menu').click(); await p.getByRole('menuitem', { name: 'Save message' }).click(); ok('save a message', (await calls(p, 'message_star'))[0]?.on === true)
  await p.locator('.follow button', { hasText: 'Turn into tasks' }).click(); await p.getByRole('button', { name: 'Add tasks' }).click(); await p.waitForTimeout(80); ok('a list becomes tasks', (await calls(p, 'task_add')).length === 4)
  await p.keyboard.press('Control+Shift+N'); await p.waitForTimeout(120); await p.fill('#composer', 'secret'); await p.keyboard.press('Enter'); await p.waitForTimeout(80); ok('private chat', (await calls(p, 'chat_send'))[0]?.args.private === true)
  await done(p)
}
if (part('use')) { // zoom, themes, sidebar, focus session, shortcuts overview, quick commands
  const p = await open(); const scale = async () => (await calls(p, 'settings_set')).filter((c) => 'uiScale' in c.patch).at(-1)?.patch.uiScale
  await p.keyboard.press('Control+='); await p.keyboard.press('Control+='); await p.waitForTimeout(650); ok('Ctrl+Plus zooms', (await scale()) === 1.2, await scale()); ok('zoom is shown', await p.locator('.zoom-hint').isVisible())
  await p.mouse.move(800, 400); await p.keyboard.down('Control'); await p.mouse.wheel(0, 100); await p.keyboard.up('Control'); await p.waitForTimeout(650); ok('Ctrl and wheel zoom', (await scale()) === 1.15, await scale()); await p.keyboard.press('Control+0'); await p.waitForTimeout(650); ok('Ctrl+0 resets', (await scale()) === 1)
  await p.keyboard.press('Control+Shift+L'); await p.waitForTimeout(80); ok('light theme', (await p.evaluate(() => document.documentElement.dataset.theme)) === 'light')
  const [r, g, bl] = await p.evaluate(() => { const c = document.createElement('canvas').getContext('2d'); c.fillStyle = getComputedStyle(document.body).backgroundColor; c.fillRect(0, 0, 1, 1); return [...c.getImageData(0, 0, 1, 1).data] }); ok('light means light', r + g + bl > 600, `${r},${g},${bl}`)
  await p.keyboard.press('Control+\\'); ok('narrow sidebar', (await p.locator('.side').boundingBox()).width < 90); ok('recent conversations keep their names', await p.locator('.recent .conv-tx').first().isVisible()); await p.keyboard.press('Control+\\')
  await p.keyboard.press('Control+Shift+F'); await p.keyboard.press('Enter'); await p.waitForSelector('.focus-pill'); ok('focus session runs', true)
  for (const [k, sel] of [['Control+b', '.brief'], ['Control+Shift+I', '.ins'], ['Control+/', '.sheet'], ['F1', '.help-cards'], ['Control+t', 'dialog form'], ['Control+Shift+W', '.tabs']]) { await p.keyboard.press(k); await p.waitForTimeout(120); ok(`${k} opens`, await p.locator(sel).first().isVisible()); await p.keyboard.press('Escape'); await p.waitForTimeout(40) }
  await p.getByRole('button', { name: 'Choose quick commands' }).click(); await p.getByRole('checkbox', { name: 'Clear Data' }).click(); await p.getByRole('checkbox', { name: 'Computer health' }).click(); await p.getByRole('button', { name: 'Save' }).click(); await p.waitForTimeout(80); ok('own quick commands', (await p.locator('.quick .tile').last().innerText()) === 'Computer health')
  await done(p)
}
if (part('use')) { // updates
  const p = await open({ updateReady: '9.9.9' }); await p.locator('.update-pill').click(); await p.getByRole('button', { name: 'Restart and install' }).click(); ok('a prepared update installs with one click', (await calls(p, 'update_install')).length === 1); await done(p)
}
if (part('use')) { // action permissions by group
  const p = await open(); await p.keyboard.press('Control+,'); await p.locator('#st-privacy').click(); await p.locator('.act-group summary').nth(1).click(); await p.locator('.act-group[open] select').first().selectOption('allow'); ok('a group gets one permission', (await calls(p, 'settings_set')).some((c) => c.patch.toolPermissions?.open_application === 'allow')); await p.getByLabel('Find an action').fill('recycle'); ok('actions can be searched', (await p.locator('.act-group').count()) === 1); await done(p)
}

if (part('use')) { // the voice leads and the text follows it
  const p = await open({ screen: 'assistant', hears: 'Google Gemini', settings: { speakReplies: true } })
  await p.evaluate(() => {
    window.__audio = []; window.__say = []
    window.Audio = class { constructor() { this.playbackRate = 1; this.duration = 10; this.currentTime = 0; window.__audio.push(this) } play() { this.on = true; return Promise.resolve() } pause() { this.on = false } }
    const i = window.__TAURI_INTERNALS__, old = i.invoke
    i.invoke = async (c, a, o) => { if (c === 'speech_say') { window.__say.push(a.text); await new Promise((r) => { window.__voice = r }); return new ArrayBuffer(500) } return old(c, a, o) }
  })
  const shown = () => p.locator('.msg.bot').last().locator('.msg-body').innerText(), id = async () => (await p.locator('.row').last().getAttribute('data-id'))
  await p.fill('#composer', 'Tell me'); await p.keyboard.press('Enter'); await p.waitForSelector('.msg.streaming'); const m = +(await id())
  const fire = (e) => p.evaluate((e) => window.__fire('chat', e), e)
  await fire({ type: 'delta', conversationId: 5, id: m, text: 'is the first sentence of the reply. Here comes the second one, which is longer. ', reasoning: '' })
  await p.waitForFunction(() => window.__say.length > 0); await p.waitForTimeout(150)
  ok('nothing is written before the voice begins', (await shown()).trim() === 'Preparing the voice…', await shown())
  ok('the first request is one short sentence', (await p.evaluate(() => window.__say[0])) === 'Fixture is the first sentence of the reply.', await p.evaluate(() => window.__say[0]))
  await p.evaluate(() => window.__voice()); await p.waitForFunction(() => window.__audio[0]?.on); await p.evaluate(() => { window.__audio[0].currentTime = 4 }); await p.waitForTimeout(150)
  const half = (await shown()).trim(); ok('the text follows the voice', half.startsWith('Fixture is') && !half.includes('reply') && !half.includes('second'), half)
  ok('it says that it is speaking', (await p.locator('.msg.bot').last().innerText()).includes('SPEAKING'))
  await fire({ type: 'done', conversationId: 5, message: { id: m, conversationId: 5, role: 'assistant', content: 'Fixture is the first sentence of the reply. Here comes the second one, which is longer. The end.', reasoning: '', status: 'ok', error: null, provider: 'ollama', model: 'gemma3:4b', attachments: [], tools: [], createdAt: 1750065501000 } })
  await p.waitForTimeout(120); ok('a finished reply still follows the voice', !(await shown()).includes('second'))
  await p.evaluate(() => { window.__voice(); window.__audio[0].onended() }); await p.waitForFunction(() => window.__audio[1]?.on); ok('the next part was prepared while the first one played', (await p.evaluate(() => window.__say[1])).startsWith('Here comes'), await p.evaluate(() => window.__say.join(' # ')))
  await p.locator('.msg.bot .more', { hasText: 'Show all' }).click(); await p.waitForTimeout(80); ok('the whole text can be shown at once', (await shown()).includes('The end.') && !(await p.evaluate(() => window.__audio[1].on)))
  // a second reply, stopped by an error
  await p.fill('#composer', 'Again'); await p.keyboard.press('Enter'); await p.waitForFunction((m) => +document.querySelector('.row:last-child').dataset.id > m, m); const k = +(await id())
  await fire({ type: 'done', conversationId: 5, message: { id: k, conversationId: 5, role: 'assistant', content: 'Partly', reasoning: '', status: 'error', error: '{"code":"unavailable","message":"The provider is having trouble right now."}', provider: 'gemini', model: 'x', attachments: [], tools: [], createdAt: 1750065501000 } })
  await p.waitForTimeout(80); ok('an error is shown at once', (await p.locator('.msg.bot').last().innerText()).includes('having trouble') && (await shown()).includes('Partly'))
  await done(p)
}
if (part('use')) { // answers asked for in another window stay silent, and text comes at once without the voice
  const p = await open({ screen: 'assistant', settings: { speakReplies: true } })
  await p.evaluate(() => { window.__fire('chat', { type: 'start', conversationId: 5, user: null, assistant: { id: 900, conversationId: 5, role: 'assistant', content: '', reasoning: '', status: 'streaming', error: null, attachments: [], tools: [], createdAt: Date.now() } }); window.__fire('chat', { type: 'delta', conversationId: 5, id: 900, text: 'From the other window. ', reasoning: '' }) }); await p.waitForTimeout(150)
  ok('another window is not spoken twice', !(await calls(p, 'speech_say')).length && (await p.locator('.msg.bot').last().innerText()).includes('From the other window')); await done(p)
}
if (part('use')) { // cards: hide, undo, fold, columns, extra cards
  const p = await open(); const cards = async () => (await calls(p, 'settings_set')).filter((c) => 'cards' in c.patch).at(-1)?.patch.cards
  await p.locator('.card.cpu').hover(); await p.locator('.card.cpu .card-menu').click(); await p.getByRole('menuitem', { name: 'Hide this card' }).click(); await p.waitForTimeout(120)
  ok('a card can be hidden on the card itself', !(await p.locator('.card.cpu').count()) && (await cards()).cpu === 'off'); await p.locator('.toast .link').click(); await p.waitForTimeout(120); ok('and brought back with Undo', await p.locator('.card.cpu').isVisible())
  await p.keyboard.press('Alt+a'); await p.getByRole('switch', { name: 'Welcome and globe' }).click(); await p.waitForTimeout(100); ok('cards can be chosen in a list', !(await p.locator('.hero').count())); await p.getByRole('combobox', { name: 'Notes' }).selectOption('on'); await p.keyboard.press('Escape'); await p.waitForTimeout(80); ok('an extra card can stay for good', await p.locator('.xadd').isVisible())
  await p.fill('.xadd input', 'Buy milk'); await p.keyboard.press('Enter'); await p.waitForTimeout(80); ok('a note is added on its card', (await calls(p, 'item_save'))[0]?.item.title === 'Buy milk')
  await p.keyboard.press('Control+2'); await p.locator('.core .fold-btn').click(); await p.waitForTimeout(80); ok('a card folds to its title', !(await p.locator('.core .lines').count()) && (await cards()).core === 'fold'); await p.locator('.core .fold-btn').click(); await p.waitForTimeout(80); ok('and opens again', await p.locator('.core .lines').isVisible())
  const w = (await p.locator('.ast-main').boundingBox()).width; await p.locator('.side-tool').click(); await p.waitForTimeout(100); ok('the right column gives its room to the conversation', (await p.locator('.ast-main').boundingBox()).width > w + 300 && !(await p.locator('.ast-side').count())); await p.keyboard.press('Alt+\\'); await p.waitForTimeout(100); ok('and returns by key', await p.locator('.ast-side').isVisible())
  await p.keyboard.press('Control+,'); await p.locator('#st-cards').click(); await p.getByRole('button', { name: 'Show all cards as designed' }).click(); await p.waitForTimeout(80); ok('everything can be reset', JSON.stringify(await cards()) === '{}'); await done(p)
}
if (part('use')) { // more cards and columns after zooming out
  const p = await open({}, { width: 3356, height: 1888 }); ok('zoomed out, more cards appear', (await p.locator('.more-row .xcard').count()) === 3)
  await p.keyboard.press('Control+,'); await p.locator('#st-accessibility').click(); await p.waitForTimeout(80); const xs = await p.locator('.set-row').evaluateAll((l) => new Set(l.map((e) => Math.round(e.getBoundingClientRect().left))).size); ok('settings use several columns', xs >= 3, xs); await done(p)
}
if (part('use')) { // one state everywhere, with its explanation
  const p = await open({ screen: 'assistant', ai: 'busy' }); ok('the header and the assistant agree', (await p.locator('.head-pill').innerText()) === 'AI busy' && (await p.locator('.state-pill').innerText()) === 'BUSY')
  await p.locator('.head-pill').click(); ok('both parts are explained', (await p.locator('.status-rows li').count()) === 2 && (await p.locator('.status-rows').innerText()).includes('Connected')); await p.getByRole('button', { name: 'Check again' }).click(); await p.waitForTimeout(80); ok('it can be checked again', (await calls(p, 'provider_models')).length > 0); await p.keyboard.press('Escape')
  await p.evaluate(() => window.__fire('network', false)); await p.waitForTimeout(80); ok('without a network both say offline', (await p.locator('.head-pill').innerText()) === 'Offline' && (await p.locator('.state-pill').innerText()) === 'OFFLINE'); await done(p)
}
if (part('use')) { // tooltips
  const p = await open(); await p.locator('.head-right button.head-ic').first().hover(); await p.waitForSelector('.tip'); const text = await p.locator('.tip').innerText(); ok('a tooltip has name, shortcut and explanation', text.includes('Settings') && text.includes('Ctrl+,') && text.includes('Models, voice'), text)
  const inside = await p.locator('.tip').evaluate((e) => { const r = e.getBoundingClientRect(); return r.right <= innerWidth && r.bottom <= innerHeight && r.left >= 0 }); ok('it stays inside the window', inside); await p.keyboard.press('Escape'); await p.waitForTimeout(160); ok('Escape closes it', !(await p.locator('.tip').count()))
  await p.locator('.card.memory header').hover(); await p.waitForSelector('.tip'); ok('cards explain themselves', (await p.locator('.tip').innerText()).includes('working memory')); await p.mouse.move(700, 5); await p.waitForTimeout(260); ok('it leaves with the pointer', !(await p.locator('.tip').count()))
  await p.locator('.nav').nth(1).focus(); await p.keyboard.press('Shift+Tab'); await p.keyboard.press('Tab'); await p.waitForSelector('.tip'); ok('the keyboard opens it too', true); ok('names stay for screen readers', (await p.locator('.head-right button.head-ic').first().getAttribute('aria-label')) === 'Settings'); await done(p)
}
if (part('use')) { // graphs of a day with pauses
  const p = await open({ gaps: true }); ok('pauses are shaded and bridged', (await p.locator('.mon .ch-gap').count()) >= 1 && (await p.locator('.mon path[stroke-dasharray="2 5"]').count()) >= 4)
  const b = await p.locator('.mon .ch-gap rect').first().boundingBox(); await p.mouse.move(b.x + b.width / 2, b.y + 30); await p.waitForSelector('.mon .ch-tip'); ok('a pause says what it is', (await p.locator('.mon .ch-tip').innerText()).includes('closed')); await done(p)
}
if (part('use')) { // every shortcut inside NEXUS does something and nothing breaks
  const outside = readFileSync('src-tauri/src/hotkeys.rs', 'utf8').match(/GLOBAL: &\[&str\] = &\[([^\]]+)\]/)[1].match(/\w+/g)
  const p = await open({ screen: 'assistant', suggestions: true }); const all = await p.evaluate(() => window.__TAURI_INTERNALS__.invoke('settings_get').then((s) => s.shortcuts)); let n = 0
  await p.evaluate(() => window.addEventListener('nexus-command', (e) => { window.__ran = e.detail }))
  const inside = Object.entries(all).filter(([id]) => !outside.includes(id))
  for (const [id, keys] of inside) {
    for (let k = 0; k < 4 && (await p.locator('dialog[open],.tour,.talk,.find').count()); k++) { await p.keyboard.press('Escape'); await p.waitForTimeout(20) }
    if (!(await p.locator('.ast').count())) await p.keyboard.press('Control+2')
    await p.evaluate(() => { window.__ran = '' }); await p.keyboard.press(keys.replace('Ctrl', 'Control').replace(/^(.*)\+(\w)$/, (_, a, b) => `${a}+${/[A-Z]/.test(b) && !a.includes('Shift') ? b.toLowerCase() : b}`)); await p.waitForTimeout(25)
    const ran = await p.evaluate(() => window.__ran); if (ran === id) n++; else ok(`${keys} runs ${id}`, false, ran); if (await p.locator('.fatal').count()) { ok(`${id} breaks nothing`, false); break }
  }
  ok(`${n} shortcuts work`, n === inside.length && n >= 100, `${n} of ${inside.length}`); await done(p)
}

if (part('use')) { // a spoken question: the old answer goes at once, the new words come first
  const p = await open({ screen: 'assistant', hears: 'Google Gemini' })
  await p.evaluate(() => { const i = window.__TAURI_INTERNALS__, old = i.invoke; window.Audio = class { constructor() { this.duration = 5; this.currentTime = 5 } play() { setTimeout(() => this.onended?.(), 400); return Promise.resolve() } pause() {} }; i.invoke = async (c, a, o) => { if (c === 'speech_say') return new ArrayBuffer(500); if (c === 'mic_words') { await new Promise((r) => { window.__heard = r }); return 'And what about tomorrow?' } return old(c, a, o) } })
  await someoneSpeaks(p); await p.keyboard.press('Control+Shift+M'); await p.waitForFunction(() => !!window.__heard)
  const during = await p.locator('.talk-log').innerText(); ok('while the voice becomes text the last answer is not shown', !during.includes('finance') && during.includes('Writing down'), during)
  await p.evaluate(() => window.__heard()); await p.waitForFunction(() => document.querySelector('.talk-me')?.innerText.includes('tomorrow')); const after = await p.locator('.talk-log').innerText(); ok('what was said appears before any answer', !after.includes('finance'), after)
  await p.evaluate(() => window.__finish()); await p.waitForFunction(() => document.querySelector('.talk-it')?.innerText.includes('Fixture reply')); ok('then the new answer', true); await p.evaluate(() => window.__fire('halt')); await p.waitForTimeout(80); ok('Esc twice anywhere ends it', !(await p.locator('.talk').count())); await done(p)
}
if (part('use')) { // another model steps in
  const p = await open({ screen: 'assistant', settings: { speakReplies: false } }); await p.fill('#composer', 'Hi'); await p.keyboard.press('Enter'); await p.waitForSelector('.msg.streaming'); const id = +(await p.locator('.row').last().getAttribute('data-id'))
  await p.evaluate((id) => { window.__fire('chat', { type: 'reset', conversationId: 5, id }); window.__fire('chat', { type: 'tools', conversationId: 5, id, tools: [{ id: 'unavailable', name: 'switch_model', title: 'Another model answers', detail: 'gemini-3.8-flash', status: 'ok', result: 'qwen3.5:4b' }] }); window.__fire('chat', { type: 'delta', conversationId: 5, id, text: 'From the helper', reasoning: '' }) }, id); await p.waitForTimeout(80)
  const text = await p.locator('.msg.bot').last().innerText(); ok('the reply begins again and says who answers', !text.includes('Fixture') && text.includes('From the helper') && /QWEN 3.5.*answers for GEMINI 3.8/i.test(text) && text.includes('overloaded'), text); await done(p)
}
if (part('use')) { // the sidebar on every screen
  const p = await open(); const wide = async () => (await p.locator('.side').boundingBox()).width > 200, main = async () => (await p.locator('main').boundingBox()).x
  for (const s of ['1', '2', '3', '4', ',']) { await p.keyboard.press(`Control+${s}`); await p.waitForTimeout(60); ok(`the sidebar button is on screen ${s}`, await p.locator('.side-toggle').isVisible()) }
  const x = await main(); await p.locator('.side-toggle').click(); await p.mouse.move(900, 500); await p.waitForTimeout(450); ok('it makes the sidebar narrow', !(await wide()) && (await main()) < x - 150)
  const narrow = await main(); await p.locator('.nav').nth(2).hover(); await p.waitForTimeout(700); ok('pointing opens it over the page', (await wide()) && (await main()) === narrow); await p.mouse.move(900, 500); await p.waitForTimeout(600); ok('and it closes again', !(await wide()))
  await p.locator('.side-toggle').click(); await p.waitForTimeout(150); ok('the button makes it wide for good', (await wide()) && (await main()) === x); await done(p)
  const q = await open({ settings: { railHover: false } }, { width: 1100, height: 800 }); await q.locator('.nav').nth(2).hover(); await q.waitForTimeout(600); ok('opening by pointing can be turned off', (await q.locator('.side').boundingBox()).width < 100); await q.locator('.side-toggle').click(); await q.waitForTimeout(200); ok('in a small window the button opens it over the page', (await q.locator('.side').boundingBox()).width > 200); await q.keyboard.press('Escape'); await q.waitForTimeout(100); ok('Escape closes it', (await q.locator('.side').boundingBox()).width < 100); await done(q)
}
if (part('use') || part('move')) { // moving cards and sidebars with the pointer
  const p = await open(), box = (sel) => p.locator(sel).first().boundingBox(), mid = (b) => [b.x + b.width / 2, b.y + b.height / 2]
  const drag = async (from, to, before) => { await p.mouse.move(...from); await p.mouse.down(); await p.mouse.move(from[0] + 12, from[1] + 12, { steps: 3 }); await p.mouse.move(...to, { steps: 8 }); if (before) await before(); await p.mouse.up(); await p.waitForTimeout(120) }
  const head = async (id) => { const b = await box(`[data-card="${id}"]`); return [b.x + b.width * 0.42, b.y + 22] }
  const stored = () => p.evaluate(() => window.__calls.filter((c) => c[0] === 'settings_set' && 'layout' in c[1].patch).at(-1)?.[1].patch.layout), order = () => p.evaluate(() => [...document.querySelectorAll('.board [data-card]')].map((x) => x.dataset.card).join(' '))
  const start = await order(), was = await box('[data-card="monitor"]')
  await drag(await head('monitor'), mid(await box('[data-card="recent"]')), async () => ok('it says what will happen', (await p.locator('.held').innerText()).includes('Swap places') && (await p.locator('.swap-spot').count()) > 5))
  ok('two cards change places', /recent quick monitor/.test(await order()), await order())
  const wide = await box('[data-card="recent"]'); ok('and every card is still there', (await order()).split(' ').length === start.split(' ').length && Math.abs(wide.y - was.y) < 40)
  await p.locator('.toast button', { hasText: 'Undo' }).click(); await p.waitForTimeout(80); ok('undo puts them back', (await order()) === start, await order())
  const area = await box('.dash'), free = [area.x + area.width * 0.62, area.y + 70]; await drag(await head('quick'), free)
  const f = await box('.float-card'); ok('dropped anywhere it lies there freely', !!f && Math.abs(f.y + 22 - free[1]) < 12 && Math.abs(f.x + f.width * 0.42 - free[0]) < 16, f)
  ok('the others close the gap', !(await p.locator('.dash-grid [data-card="quick"]').count()))
  const h = await box('.float-size'); await drag(mid(h), [h.x + 90, h.y + 75]); const g = await box('.float-card'); ok('its size can be changed', g.width > f.width + 60 && g.height > f.height + 50, [f, g])
  ok('its buttons still work', await p.locator('.float-card .tile').first().click().then(() => p.locator('dialog[open]').isVisible())); await p.keyboard.press('Escape')
  await drag([g.x + g.width * 0.42, g.y + 22], [area.x + area.width + 15, area.y + area.height + 15]); const edge = await box('.float-card'); ok('it never leaves the page', edge.x + edge.width <= area.x + area.width + 1 && edge.y + edge.height <= area.y + area.height + 1, edge)
  const m = await box('[data-card="monitor"]'); if (await p.locator('.float-card').count()) { const c = await box('.float-card'); await drag([c.x + c.width * 0.42, c.y + 22], [m.x + m.width - 6, m.y + m.height / 2]) }
  ok('dropped at an edge it is back in a row', !(await p.locator('.float-card').count()) && /monitor quick/.test(await order()), await order())
  await drag(await head('cpu'), [m.x + 60, m.y + 60]); await p.keyboard.press('Escape'); const n = await order(); await p.mouse.move(...(await head('memory'))); await p.mouse.down(); await p.mouse.move(700, 500, { steps: 5 }); await p.keyboard.press('Escape'); await p.mouse.up(); await p.waitForTimeout(80); ok('Escape cancels a move', (await order()) === n && !(await p.locator('.held').count()))
  await p.locator('[data-card="notes"], [data-card="feed"]').first().hover(); await p.locator('[data-card="feed"] .card-menu').click(); await p.getByRole('menuitem', { name: 'Move left' }).click(); await p.waitForTimeout(80); ok('the menu moves a card without a mouse', /feed hero/.test(await order()), await order())
  await p.evaluate(() => window.__calls.length); ok('it is stored', !!(await stored())?.rows?.dashboard)
  // the sidebar
  const s = await box('.side'), grip = [s.x + s.width / 2, s.y + 7]; await drag(grip, [1660, 400]); const r = await box('.side'); ok('the sidebar moves to the right', r.x > 1250 && (await box('main')).x < 40, r)
  await p.screenshot({ path: 'tests/visual/out/move-right.png' })
  await drag([r.x + r.width / 2, r.y + 7], [800, 300]); const fr = await box('.side'); ok('or lies anywhere', fr.x > 500 && fr.x < 900 && (await box('main')).width > 1600, fr)
  await p.screenshot({ path: 'tests/visual/out/move-free.png' })
  await drag([fr.x + fr.width / 2, fr.y + 7], [20, 400]); const lf = await box('.side'); ok('and back to the left', Math.abs(lf.x - s.x) < 3 && Math.abs(lf.width - s.width) < 3, lf)
  await drag([lf.x + lf.width - 3, 500], [lf.x + lf.width + 84, 500]); ok('its width can be changed', (await box('.side')).width > lf.width + 60, await box('.side'))
  ok('the navigation still works', await p.locator('.nav').nth(1).click().then(() => p.locator('.ast').isVisible()))
  // a side column
  const col = () => p.evaluate(() => [...document.querySelectorAll('.ast-side [data-card]')].map((x) => x.dataset.card).join(' ')); await drag(await head('core'), mid(await box('[data-card="stats"]'))); ok('cards of a column change places', (await col()).startsWith('stats core'), await col())
  await drag(await head('stats'), [(await box('.ast')).x + 12, 500]); ok('the column changes sides', (await box('.ast-side')).x < (await box('.ast-main')).x)
  await p.screenshot({ path: 'tests/visual/out/move-assistant.png' })
  await p.keyboard.press('Control+3'); await drag(await head('info'), mid(await box('[data-card="logs"]'))); ok('cards of the system page move as well', /logs/.test((await order()).split(' ').slice(2, 5).join(' ')), await order())
  await p.setViewportSize({ width: 820, height: 900 }); await p.waitForTimeout(250); ok('a small window keeps its own order', (await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth)) && (await p.locator('.side').boundingBox()).y > 700)
  await done(p)
}
if (part('use') || part('look')) { // pages of a long file: the number can be emptied and written anew, finding reaches every page
  const N = 40, text = Array.from({ length: N }, (_, i) => `[Page ${i + 1}]\nThis is page number ${i + 1}.${[4, 21, 39].includes(i) ? ' Here is a giraffe.' : ''}`).join('\n\n'), docs = [{ name: 'long.pdf', view: 'pages', pages: Array.from({ length: N }, (_, i) => (i === 7 ? [842, 595] : [595, 842])), text }, { name: 'talk.pptx', view: 'slides', text: Array.from({ length: 9 }, (_, i) => `[Slide ${i + 1}]\nTitle ${i + 1}`).join('\n'), slides: Array.from({ length: 9 }, (_, i) => ({ title: `Title ${i + 1}`, lines: ['A line'], pictures: [], notes: '' })) }, { name: 'plan.docx', view: 'doc', text: 'x', blocks: Array.from({ length: 24 }, (_, i) => (i % 3 ? { t: 'text', runs: [{ x: 'Some words that fill the page. '.repeat(20) }], list: false } : { t: 'head', level: 1 + (i % 2), text: `Chapter ${i / 3 + 1}` })) }]
  const p = await open({ screen: 'assistant', files: true, docs, settings: { speakReplies: false } }), look = async (n) => { await p.locator('.me .file-look').nth(n).click(); await p.waitForSelector('.looking .pv-scroll'); await p.waitForTimeout(150) }
  await p.evaluate((docs) => { const i = window.__TAURI_INTERNALS__, old = i.invoke; i.invoke = async (c, a, o) => (c === 'preview_words' ? docs[a.source.index].text.split(/\n?\n?\[(?:Page|Slide) \d+\]\n/).slice(1)[a.page].split('\n').map((l, y) => l.split(' ').map((w, x) => [w, 0.05 + x * 0.1, 0.1 + y * 0.05, 0.09, 0.03])) : old(c, a, o)) }, docs)
  await look(0); const box = p.locator('.pv-num input'), at = () => p.evaluate(() => { const s = document.querySelector('.looking .pv-scroll'), t = s.getBoundingClientRect().top + s.clientHeight * 0.4; return [...s.querySelectorAll('[data-page]')].filter((x) => x.getBoundingClientRect().top <= t).length })
  await box.click(); await p.keyboard.press('Backspace'); ok('the page number can be deleted', (await box.inputValue()) === ''); await p.keyboard.type('23'); ok('and written anew', (await box.inputValue()) === '23'); await p.keyboard.press('Enter'); await p.waitForTimeout(150); ok('Enter goes to that page', (await at()) === 23 && (await box.inputValue()) === '23', [await at(), await box.inputValue()])
  await p.waitForTimeout(500); ok('and the number stays right', (await box.inputValue()) === '23' && (await at()) === 23, [await at(), await box.inputValue()])
  await p.keyboard.press('Backspace'); await p.keyboard.type('7'); await p.waitForTimeout(1100); ok('without Enter a short pause goes there', (await at()) === 7, await at()); await p.keyboard.press('Control+a'); await p.keyboard.type('999'); await p.keyboard.press('Enter'); await p.waitForTimeout(150); ok('a number that is too high goes to the last page', (await box.inputValue()) === '40', await box.inputValue())
  await p.keyboard.press('Backspace'); await p.keyboard.type('abc'); ok('letters are not accepted', (await box.inputValue()) === ''); await p.keyboard.press('Tab'); ok('an empty box shows the page again', (await box.inputValue()) === '40', await box.inputValue())
  await p.locator('.pv-thumb').nth(11).click(); await p.waitForTimeout(150); ok('a small picture of a page leads there', (await at()) === 12 && (await box.inputValue()) === '12' && (await p.locator('.pv-thumb.on').innerText()).trim() === '12', [await at(), await box.inputValue()])
  await p.locator('.pv-tools [aria-label="Zoom in"]').click(); await p.waitForTimeout(150); ok('zooming stays on the page', (await at()) === 12 && (await box.inputValue()) === '12', await at()); await p.locator('.pv-tools [aria-label="Whole page or full width"]').click(); await p.waitForTimeout(400); const fit = await p.evaluate(() => { const s = document.querySelector('.looking .pv-scroll').getBoundingClientRect(), r = document.querySelector('[data-page="11"]').getBoundingClientRect(); return [r.top - s.top, s.bottom - r.bottom, r.height, s.height] }); ok('a whole page fits into the window', fit[0] >= 0 && fit[1] >= -8, fit); await p.locator('.pv-tools .link').first().click(); await p.waitForTimeout(100)
  await p.locator('.looking .pv-scroll').hover(); await p.mouse.wheel(0, 3000); await p.waitForTimeout(500); ok('scrolling moves the number along', +(await box.inputValue()) === (await at()) && (await at()) > 12, [await at(), await box.inputValue()])
  await p.fill('#pv-find', 'giraffe'); await p.waitForTimeout(100); ok('places on pages that are not drawn yet are found', (await p.locator('.pv-hits li').count()) === 3, await p.locator('.pv-left').innerText()); await p.locator('.pv-hits button').nth(2).click(); await p.waitForFunction(() => document.querySelector('.hit.here')); ok('a result leads to its page and marks the word', (await at()) === 40 || (await box.inputValue()) === '40', [await at(), await box.inputValue()])
  await p.locator('#pv-find').focus(); await p.keyboard.press('Enter'); await p.waitForFunction(() => document.querySelector('[data-page="4"] .hit.here')); ok('Enter goes on to the next place', (await p.locator('.pv-head form small').innerText()) === '1/3' && (await box.inputValue()) === '5', [await p.locator('.pv-head form small').innerText(), await box.inputValue()]); await p.screenshot({ path: 'tests/visual/out/look-find.png' })
  await p.keyboard.press('Escape'); await p.locator('.looking .pv-scroll').focus(); await p.keyboard.press('End'); await p.waitForTimeout(100); await p.keyboard.press('PageUp'); await p.waitForTimeout(750); ok('keys turn the pages', (await box.inputValue()) === '39', await box.inputValue())
  await p.locator('.looking [aria-label="Close"]').click(); await look(0); ok('the next time the file continues where it was left', (await box.inputValue()) === '39' && /Continued on page 39/.test(await p.locator('.pv-resumed').innerText()), await box.inputValue()); await p.locator('.pv-resumed button').click(); await p.waitForTimeout(700); ok('or from the beginning', (await box.inputValue()) === '1')
  { const w = (await p.locator('.pv-info').boundingBox()).width, s = await p.locator('.pv-split.right').boundingBox(); await p.mouse.move(s.x + 5, s.y + 200); await p.mouse.down(); await p.mouse.move(s.x - 95, s.y + 200, { steps: 4 }); await p.mouse.up(); ok('its columns can be made wider', (await p.locator('.pv-info').boundingBox()).width > w + 80); await p.locator('[aria-label="Fill the window"]').click(); ok('it can fill the window', (await p.locator('.looking').boundingBox()).width >= 1677); await p.locator('[aria-label="Smaller window"]').click() }
  await p.locator('[aria-label="Next file"]').click(); await p.waitForSelector('.pv-slide'); await box.click(); await p.keyboard.type('6'); await p.keyboard.press('Enter'); await p.waitForTimeout(600); ok('slides count along as well', (await box.inputValue()) === '6' && (await p.locator('.pv-heads .on').innerText()).includes('Title 6'), await box.inputValue())
  await p.locator('[aria-label="Next file"]').click(); await p.waitForSelector('.pv-paper'); await p.waitForSelector('.pv-heads'); await p.locator('.pv-heads button').nth(5).click(); await p.waitForTimeout(100); ok('the contents lead to a chapter', await p.evaluate(() => { const h = [...document.querySelectorAll('.pv-paper h3')][5].getBoundingClientRect(), s = document.querySelector('.looking .pv-scroll').getBoundingClientRect(); return Math.abs(h.top - s.top) < 60 })); await done(p)
}
if (part('use') || part('look')) { // looking into files
  const p = await open({ screen: 'assistant', files: true, settings: { speakReplies: false } }), dlg = p.locator('dialog.looking'), shot = (n) => p.screenshot({ path: `tests/visual/out/look-${n}.png` })
  const look = async (n) => { await p.locator('.me .file-look').nth(n).click(); await dlg.waitFor(); await p.waitForTimeout(260) }, shut = async () => { await dlg.getByRole('button', { name: 'Close' }).click(); await p.waitForTimeout(60) }
  await p.locator('.cite').click(); await dlg.waitFor(); await p.waitForTimeout(500); ok('a mark in an answer opens the file at its page', (await p.locator('.pv-num input').inputValue()) === '2', await p.locator('.pv-num input').inputValue()); await shot('pdf')
  ok('all pages are there', (await p.locator('.pv-page').count()) === 3); ok('important things are listed', /14 March 2026/.test(await p.locator('.pv-info').innerText()) && /anna@example.org/.test(await p.locator('.pv-info').innerText()) && /3\.500/.test(await p.locator('.pv-info').innerText()), await p.locator('.pv-info').innerText())
  await p.fill('#pv-find', 'report'); await p.waitForTimeout(100); ok('words on a page are found', (await p.locator('.pv-words .hit').count()) > 0 && (await p.locator('.pv-head form small').innerText()) === '1')
  await p.keyboard.press('Escape'); ok('Escape first ends the search', (await dlg.count()) === 1 && (await p.inputValue('#pv-find')) === '')
  await p.locator('.pv-tools button', { hasText: 'Words only' }).click(); ok('words only', /Quarterly report/.test(await p.locator('.pv-body').innerText())); await p.locator('.pv-text p').nth(1).click({ clickCount: 3 }); await p.waitForSelector('.pv-pop'); ok('selected words can be asked about', (await p.locator('.pv-pop button').count()) === 7)
  await p.locator('.pv-pop button', { hasText: 'Explain' }).click(); await p.waitForTimeout(80); ok('the question reaches the model', /Explain this in simple words[\s\S]*> Quarterly report/.test((await calls(p, 'chat_send'))[0]?.args.text ?? '')); await p.evaluate(() => window.__finish()); await p.waitForFunction(() => /Fixture reply/.test(document.querySelector('.pv-it')?.innerText ?? '')); ok('and is answered beside the file', (await dlg.count()) === 1 && /Explain this/.test(await p.locator('.pv-me').innerText())); await shot('ask'); await shut()
  await look(0); await p.locator('.pv-tools button', { hasText: 'Ask about a part' }).click(); const s = await p.locator('[data-page="1"] .pv-sheet').boundingBox(); await p.mouse.move(s.x + 60, s.y + 60); await p.mouse.down(); await p.mouse.move(s.x + 260, s.y + 200, { steps: 5 }); await p.mouse.up(); await p.waitForSelector('.pv-quote')
  ok('a frame around a part is attached to the next message', (await calls(p, 'preview_cut')).length === 1 && /part you marked/.test(await p.locator('.pv-quote').innerText())); await p.fill('#pv-question', 'What is this?'); await p.keyboard.press('Enter'); await p.waitForTimeout(120); ok('and asked about without leaving the file', (await calls(p, 'chat_send')).at(-1)?.args.attachments.length === 1 && (await dlg.count()) === 1); await p.evaluate(() => window.__finish()); await shut()
  await look(1); await p.locator('.pv-tr.head button').nth(1).click(); await p.waitForTimeout(60); ok('a table is sorted by a click and counted', /Sum/.test(await p.locator('.pv-data footer').innerText()) && (await p.locator('.pv-tr:not(.head)').first().innerText()).includes('0') && (await p.locator('.pv-tr').count()) < 80); await p.locator('.pv-tr.head button').nth(1).click(); await p.waitForTimeout(60); ok('and the other way round', /999|99\d/.test(await p.locator('.pv-tr:not(.head)').first().innerText())); await shot('table')
  await p.fill('#pv-find', 'Huye'); await p.waitForTimeout(80); ok('a search leaves the rows that match', /400 rows/.test(await p.locator('.pv-data footer').innerText()), await p.locator('.pv-data footer').innerText()); await shut()
  await look(2); ok('a Word document keeps its form', (await p.locator('.pv-paper h3').innerText()) === 'Our plan' && (await p.locator('.pv-paper b').innerText()) === 'must' && await p.locator('.pv-paper table').isVisible()); await shot('word'); await shut()
  await look(3); ok('slides', (await p.locator('.pv-slide').count()) === 2); await shut()
  await look(4); await p.locator('.pv-tools [aria-label="Turn"]').click(); ok('a picture can be turned', (await p.locator('.pv-sheet').getAttribute('style')).includes('90deg')); await p.mouse.move(700, 500); await p.keyboard.down('Control'); await p.mouse.wheel(0, -200); await p.keyboard.up('Control'); await p.waitForTimeout(60); ok('Ctrl and the wheel enlarge it', parseInt(await p.locator('.pv-tools .link').innerText()) > 100); await shut()
  await look(5); ok('code has colours and line numbers', (await p.locator('.pv-code .hljs-keyword').count()) > 0 && (await p.locator('.pv-code pre').first().innerText()).startsWith('1\n2')); await shut()
  await look(6); await p.locator('.pv-arc li button').first().click(); await p.waitForTimeout(60); ok('files in an archive can be read', /Text of docs\/readme/.test(await p.locator('.pv-arc').innerText())); await shut()
  await look(9); ok('a file that is gone still shows its words', /Quarterly report/.test(await p.locator('.pv-body').innerText()) && /no longer where it was/.test(await p.locator('.pv-info').innerText())); await p.locator('[aria-label="Previous file"]').click(); await p.waitForTimeout(150); ok('the next file without closing', (await p.locator('.pv-head h2').innerText()) === 'notes.md')
  await p.addScriptTag({ content: axe }).catch(() => {}); const a = await p.evaluate(() => window.axe?.run('dialog.looking', { runOnly: ['wcag2a', 'wcag2aa'] }).then((r) => r.violations.map((v) => `${v.id}: ${v.nodes[0].target}`))); ok('everybody can use it', !a?.length, a); await shut()
  await done(p)
}
if (part('use') || part('small')) { // the small window: shrinking, dictating, help with marked text
  const c = await b.newContext({ viewport: { width: 330, height: 150 } }), p = await c.newPage(); p.errors = []; p.on('pageerror', (e) => p.errors.push(e.message)); await p.addInitScript(installFixture, { hears: 'Google Gemini' }); await p.goto(`${url}/?view=talk`); await p.waitForSelector('.talk-win')
  ok('nothing is cut off in the small window', await p.evaluate(() => { const w = document.querySelector('.talk-win'); return w.scrollHeight <= innerHeight + 1 && document.querySelector('.talk-win form').getBoundingClientRect().bottom <= innerHeight }))
  await p.locator('[aria-label="Shrink to a button"]').click(); ok('it shrinks to a button', (await calls(p, 'talk_size')).at(-1)?.width === 64 && await p.locator('.talk-mini').isVisible()); await p.locator('.talk-mini button').click(); ok('and comes back', await p.locator('.talk-win').isVisible())
  await p.evaluate(() => { const i = window.__TAURI_INTERNALS__, old = i.invoke; i.invoke = async (c, a, o) => (c === 'mic_words' ? 'Dear Anna' : old(c, a, o)); navigator.mediaDevices.getUserMedia = async () => { const c = new AudioContext(), o = c.createOscillator(), g = c.createGain(), d = c.createMediaStreamDestination(); g.gain.value = 0.5; o.connect(g).connect(d); o.start(); setTimeout(() => { g.gain.value = 0 }, 1200); return d.stream } })
  await p.evaluate(() => window.__fire('run-command', 'dictateAnywhere')); await p.waitForFunction(() => window.__calls.some((x) => x[0] === 'dictated'), null, { timeout: 15_000 }); ok('dictated words go to the program', (await calls(p, 'dictated'))[0].text === 'Dear Anna'); await p.waitForTimeout(80); ok('and are shown', /Dear Anna\./.test(await p.locator('.talk-log').innerText())); await p.screenshot({ path: 'tests/visual/out/small-dictate.png' })
  await p.evaluate(() => window.__fire('run-command', 'writeTools')); await p.waitForSelector('.talk-write blockquote'); ok('the marked text is shown', (await p.locator('blockquote').innerText()) === 'i has a appel' && (await p.locator('.talk-wishes button').count()) === 9); await p.setViewportSize({ width: 330, height: 260 }); await p.screenshot({ path: 'tests/visual/out/small-write.png' })
  await p.locator('.talk-wishes button', { hasText: 'Correct' }).click(); await p.waitForSelector('.talk-out'); ok('it is corrected', (await p.locator('.talk-out').innerText()) === 'I have an apple.' && /Correct spelling/.test(await p.evaluate(() => window.__wish))); await p.getByRole('button', { name: 'Replace' }).click(); await p.waitForTimeout(60); const put = (await calls(p, 'helper_put'))[0]; ok('and replaced where it was marked', put?.text === 'I have an apple.' && put?.window === 77); ok('then the window leaves', (await calls(p, 'window_action')).some((x) => x.action === 'hide'))
  await p.evaluate(() => window.__fire('run-command', 'writeTools')); await p.waitForSelector('.talk-write'); await p.addScriptTag({ content: axe }).catch(() => p.evaluate(axe)); const r = await p.evaluate(() => window.axe.run(document, { runOnly: ['wcag2a', 'wcag2aa'] })); ok('axe writing help', !r.violations.length, r.violations.map((v) => `${v.id}: ${v.nodes[0].target} ${v.nodes[0].any[0]?.message ?? ''}`).join(' | ')); await done(p)
}
if (part('use') || part('small')) { // the voice speaks the language of the text, online first
  const p = await open({ screen: 'assistant', order: [{ id: 'natural', name: 'Microsoft' }, { id: 'windows', name: 'Windows' }], settings: { speakReplies: false } })
  await p.evaluate(() => { const i = window.__TAURI_INTERNALS__, old = i.invoke; window.__win = []; window.speechSynthesis.getVoices = () => [{ voiceURI: 'Mark', name: 'Mark', lang: 'en-US', localService: true }, { voiceURI: 'Hortense', name: 'Hortense', lang: 'fr-FR', localService: true }]; window.SpeechSynthesisUtterance = class { constructor(t) { this.text = t } }; window.speechSynthesis.speak = (u) => { window.__win.push([u.voice.name, u.text]); setTimeout(() => { u.onstart?.(); u.onend?.() }, 5) }; i.invoke = async (c, a, o) => { if (c === 'natural_say') { window.__calls.push([c, a]); if (window.__down) throw { code: 'unavailable', message: 'x' }; window.__fire('voice', { k: 'start', i: 0, n: 0 }); return null } return old(c, a, o) } })
  const say = (text) => p.evaluate((x) => window.__fire('speak', x), text)
  await say('Bonjour Emmy ! Je peux tout à fait parler français avec vous.'); await p.waitForTimeout(300); const n = await calls(p, 'natural_say'); ok('French is spoken in French by the natural voice', n.length > 0 && n.every((x) => x.lang === 'fr') && !(await p.evaluate(() => window.__win.length)), n)
  await p.evaluate(() => { window.__down = true }); await say('Bonjour Emmy ! Je peux tout à fait parler français avec vous.'); await p.waitForTimeout(400); const w = await p.evaluate(() => window.__win); ok('without internet the French voice of Windows reads it, not the English one', w.length > 0 && w.every((x) => x[0] === 'Hortense'), w); ok('and NEXUS says so once', (await p.locator('.toast', { hasText: 'A voice of Windows speaks' }).count()) === 1)
  await p.evaluate(() => { window.__win = [] }); await say('Hola, ¿cómo estás? Puedo ayudarte con eso.'); await p.waitForTimeout(400); ok('a language nobody speaks is not read in a wrong voice', !(await p.evaluate(() => window.__win.length)) && /speaks Spanish/.test(await p.locator('.toasts').innerText())); await done(p)
}
if (part('use') || part('small')) { // notes of a meeting
  const p = await open(); await p.keyboard.press('Control+k'); await p.keyboard.type('Meeting notes'); await p.waitForTimeout(350); await p.keyboard.press('Enter'); await p.waitForSelector('.meet-start'); ok('it tells about the others before it begins', /Tell the others/.test(await p.locator('dialog').innerText()) && !(await calls(p, 'meeting_do')).length); await p.getByRole('button', { name: 'Start taking notes' }).click(); await p.waitForSelector('.meet-lines p'); ok('what is said appears with the speaker', (await p.locator('.meet-lines p').count()) === 2 && /Others/.test(await p.locator('.meet-lines').innerText()))
  await p.getByRole('button', { name: 'Go on in the background' }).click(); ok('every screen shows that NEXUS listens', await p.locator('.mic-banner.meeting').isVisible()); await p.keyboard.press('Control+3'); ok('also after changing the screen', await p.locator('.mic-banner.meeting').isVisible()); await p.locator('.mic-banner.meeting button', { hasText: 'Show' }).click(); await p.getByRole('button', { name: 'Stop and sum up' }).click(); await p.getByRole('button', { name: 'Add 2 tasks' }).click(); await p.waitForTimeout(80); ok('tasks are added', (await calls(p, 'task_add')).map((x) => x.title).join('|') === 'Alex: write the plan|Ann: call the bank'); await p.screenshot({ path: 'tests/visual/out/meeting.png' }); await done(p)
}
if (part('use')) { // the small window for speaking
  const c = await b.newContext({ viewport: { width: 440, height: 330 } }), p = await c.newPage(); p.errors = []; p.on('pageerror', (e) => p.errors.push(e.message)); await p.addInitScript(installFixture, { hears: 'Google Gemini' }); await p.goto(`${url}/?view=talk`); await p.waitForSelector('.talk-win')
  // The stand-in microphone of the browser beeps, which counts as speech here. Nobody speaks in this test.
  await p.evaluate(() => { navigator.mediaDevices.getUserMedia = async () => new AudioContext().createMediaStreamDestination().stream })
  await p.evaluate(() => window.__fire('run-command', 'conversationMode')); await p.waitForSelector('.talk-win.listening'); ok('the shortcut starts listening', true)
  await p.fill('.talk-win form input', 'Open Notepad'); await p.keyboard.press('Enter'); await p.waitForTimeout(150); ok('typing works as well', (await calls(p, 'chat_send'))[0]?.args.text === 'Open Notepad' && (await p.locator('.talk-me').innerText()) === 'Open Notepad')
  await p.evaluate(() => window.__fire('approval', { id: 9, conversationId: 5, tool: 'click_control', title: 'Press a button or link', risk: 'act', preview: 'Save', reason: '', remember: 'group' })); await p.getByRole('button', { name: 'Allow all steps' }).click(); const a = (await calls(p, 'approval_answer'))[0]; ok('all steps can be allowed at once', a?.allow === true && a?.remember === true); await p.evaluate(() => window.__fire('approval-closed', 9))
  await p.evaluate(() => window.__fire('halt')); await p.waitForFunction(() => window.__calls.some((x) => x[0] === 'window_action' && x[1].action === 'hide')); ok('the window leaves with the conversation', true)
  await p.evaluate(axe); const r = await p.evaluate(() => window.axe.run(document, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21aa'] })); ok('axe small talk window', !r.violations.length, r.violations.map((v) => `${v.id}: ${v.nodes[0].target} ${v.nodes[0].any[0]?.message ?? ''}`).join(' | ')); await done(p)
}
if (part('use')) { // permission for a whole conversation
  const p = await open({ screen: 'assistant' }); await p.evaluate(() => window.__fire('approval', { id: 3, conversationId: 5, tool: 'open_url', title: 'Open a web page', risk: 'act', preview: 'x', reason: '', remember: 'action' })); await p.getByRole('button', { name: 'Allow in this conversation' }).click(); ok('an action can be allowed for the conversation', (await calls(p, 'approval_answer'))[0]?.remember === true)
  await p.evaluate(() => { window.__fire('approval-closed', 3); window.__fire('approval', { id: 4, conversationId: 5, tool: 'delete_file', title: 'Delete a file', risk: 'danger', preview: 'x', reason: '', remember: null }) }); await p.waitForTimeout(80); ok('a dangerous one cannot', !(await p.getByRole('button', { name: 'Allow in this conversation' }).count())); await done(p)
}

// what a beginner needs before NEXUS can answer
if (part('new')) {
  const p = await open({ noModel: true })
  ok('without a model the setup opens by itself', await p.locator('dialog .su-ways').isVisible()); await p.keyboard.press('Escape'); ok('a line says why there is no answer', (await p.locator('.setup-banner').innerText()).includes('no AI model'))
  await p.fill('#composer', 'Hello'); await p.evaluate(() => { const o = window.__TAURI_INTERNALS__, f = o.invoke; o.invoke = async (c, a, x) => { if (c === 'chat_send' && !window.__ready) throw { code: 'no_model', message: 'x' }; if (c === 'setup_connect') window.__ready = a.key.startsWith('AIza'); return f(c, a, x) } })
  await p.keyboard.press('Enter'); await p.waitForSelector('dialog .su-ways'); ok('a question without a model opens the setup', true)
  await p.locator('.su-key input').fill('wrong'); await p.getByRole('button', { name: 'Connect' }).click(); ok('a wrong key is explained', (await p.locator('.su-way .err').innerText()).includes('does not recognise'))
  await p.locator('.su-key input').fill('AIzaSyExample'); await p.getByRole('button', { name: 'Connect' }).click(); await p.evaluate(() => window.__fire('changed', 'models')); await p.waitForTimeout(300)
  ok('the key goes to the core and leaves the field', (await calls(p, 'setup_connect')).at(-1).key === 'AIzaSyExample')
  await p.context().close()
  const q = await open({ noModel: true, found: { provider: 'ollama', service: 'Ollama', model: 'gemma3:4b', local: true } }); await q.waitForTimeout(200); ok('a model that is already there is used without questions', (await q.locator('.toast').innerText()).includes('gemma3:4b') && !(await q.locator('dialog').count())); await done(q)
  const m = await open(); await m.evaluate(() => window.__fire('navigate', 'view/setup')); ok('with a model the setup says ready', (await m.locator('.su-ready').innerText()).includes('NEXUS is ready')); await m.getByRole('button', { name: /Download \(68 MB\)/ }).click(); ok('speech is one press away', (await calls(m, 'voice_install')).length === 1); await done(m)
}
if (part('new')) { // calendar
  const p = await open(); await p.keyboard.press('Control+Shift+D')
  ok('the month shows events', await p.locator('.cal-chip', { hasText: 'Dentist' }).isVisible().catch(() => false) || (await p.locator('.cal-cell.today').innerText()).includes('Team meeting')); ok('the day lists all of them', (await p.locator('.cal-daybox').innerText()).includes('Dentist'))
  await p.locator('.cal-cell.on .cal-num').focus(); await p.keyboard.press('ArrowRight'); await p.waitForTimeout(80); ok('arrow keys walk through the days', (await p.locator('.cal-daybox h3').innerText()) === 'Tomorrow')
  await p.getByRole('checkbox', { name: 'School' }).click(); ok('a calendar can be hidden', (await calls(p, 'calendar_change'))[0]?.patch.visible === false)
  await p.getByRole('tab', { name: 'Week' }).click(); const a = await p.locator('.cal-block', { hasText: 'Team meeting' }).boundingBox(), c = await p.locator('.cal-block', { hasText: 'Review' }).boundingBox(); ok('events at the same time stand side by side', a.x + a.width <= c.x + 2 && Math.abs(c.y - a.y - 48) < 4)
  const line = await p.locator('.cal-scale span').nth(9).boundingBox(); ok('the hours stand at their lines', Math.abs(line.y + 8 - a.y) < 4, `${line.y} ${a.y}`)
  await p.locator('.cal-step .btn').click(); await p.getByRole('tab', { name: 'List' }).click(); await p.locator('.cal-line', { hasText: 'Team meeting' }).first().click(); ok('a meeting can be joined', await p.getByRole('button', { name: 'Join the meeting' }).isVisible()); ok('a foreign calendar cannot be changed', !(await p.getByRole('button', { name: 'Change', exact: true }).count()) && await p.getByRole('button', { name: 'Copy into my calendar' }).isVisible()); await p.keyboard.press('Escape'); ok('Escape closes only the event', await p.locator('.cal-body').isVisible())
  await p.getByRole('button', { name: 'New event' }).first().click(); const f = p.locator('dialog').last(); await f.locator('input').first().fill('Lunch'); await f.locator('input[type=datetime-local]').first().fill('2025-06-20T12:00'); ok('the end moves along with the start', (await f.locator('input[type=datetime-local]').nth(1).inputValue()) === '2025-06-20T13:00')
  await f.locator('input[type=datetime-local]').nth(1).fill('2025-06-20T11:00'); ok('an end before the start is refused', await f.getByRole('button', { name: 'Save' }).isDisabled()); await f.locator('input[type=datetime-local]').nth(1).fill('2025-06-20T12:30'); await f.getByLabel('Repeat').last().selectOption('FREQ=WEEKLY'); await f.getByLabel('Until (may stay empty)').fill('2025-07-31'); await f.getByRole('button', { name: 'Save' }).click()
  const e = (await calls(p, 'event_save'))[0].event; ok('the event is stored', e.title === 'Lunch' && e.end - e.start === 1_800_000 && e.rule === 'FREQ=WEEKLY;UNTIL=20250731' && e.alarm === 15); ok('and shown', (await p.locator('.cal-agenda').innerText()).includes('Lunch'))
  await p.getByRole('button', { name: 'New event' }).first().click(); const g = p.locator('dialog').last(); await g.locator('input').first().fill('Holiday'); await g.getByRole('switch').click(); await g.locator('input[type=date]').first().fill('2025-06-23'); await g.locator('input[type=date]').nth(1).fill('2025-06-24'); await g.getByRole('button', { name: 'Save' }).click(); const h = (await calls(p, 'event_save'))[1].event; ok('two whole days are two whole days', h.allDay && h.end - h.start === 172_800_000)
  await p.getByLabel('Search events').fill('exam'); await p.waitForTimeout(350); ok('events are found', (await p.locator('.cal-main .cal-line').count()) === 1); await p.getByLabel('Search events').fill('')
  await p.getByRole('button', { name: 'Add calendar' }).click(); await p.locator('.cal-way').first().click(); await p.getByRole('button', { name: 'Import' }).click(); ok('a file is imported', (await calls(p, 'calendar_import'))[0]?.token === 9)
  await p.getByRole('button', { name: 'Add calendar' }).click(); await p.locator('.cal-way').nth(2).click(); await p.locator('dialog').last().getByRole('button', { name: 'Add', exact: true }).click(); ok('holidays of the own country', (await calls(p, 'calendar_holidays'))[0]?.country === 'rw')
  await done(p)
  const d = await open(); await d.evaluate(() => window.__fire('calendar-files', [{ token: 4, name: 'Dropped', file: 'a.ics', count: 2, repeated: 0, first: Date.now(), last: Date.now(), samples: [] }])); ok('a dropped calendar file opens the calendar', (await d.locator('.cal-found').innerText()).includes('Dropped')); await done(d)
}
if (part('new')) { // plugins
  const p = await open(); await p.evaluate(() => window.__fire('navigate', 'settings/plugins')); await p.waitForSelector('.pl-grid')
  await p.getByLabel('Find a plugin').fill('cook'); await p.waitForTimeout(80); await p.getByLabel('Find a plugin').fill('recipe'); ok('plugins are found', (await p.locator('.pl-card').count()) === 1); await p.locator('.pl-card .btn').click(); await p.waitForTimeout(100); ok('and added with one press', (await calls(p, 'plugin_add'))[0]?.id === 'recipes' && (await p.locator('.pl-own').innerText()).includes('Recipes')); await p.getByLabel('Find a plugin').fill('')
  await p.locator('.pl-card', { hasText: 'Todoist' }).getByRole('button', { name: 'Add' }).click(); await p.locator('dialog input[type=password]').fill('secret'); await p.locator('dialog').getByRole('button', { name: 'Save' }).click(); ok('a plugin asks for its key', (await calls(p, 'plugin_change'))[0]?.patch.options.token === 'secret')
  await p.locator('.pl-card', { hasText: 'Playwright' }).getByRole('button', { name: 'Add' }).click(); ok('a program is never started without a clear yes', (await p.locator('dialog').innerText()).includes('npx -y @playwright/mcp@latest') && (await calls(p, 'plugin_add')).length === 2); await p.keyboard.press('Escape')
  await p.locator('.pl-own li', { hasText: 'Space' }).getByRole('switch').click(); ok('a plugin can rest', (await calls(p, 'plugin_change')).at(-1).patch.enabled === false)
  await p.locator('.cal-way').nth(1).click(); await p.locator('dialog textarea').fill('hello'); await p.getByRole('button', { name: 'Look' }).click(); ok('nonsense is refused', (await p.locator('dialog .err').innerText()).includes('neither')); await p.locator('dialog textarea').fill('https://example.org/mcp'); await p.getByRole('button', { name: 'Look' }).click(); await p.locator('dialog .cal-found .btn').click(); ok('an address becomes a plugin', (await calls(p, 'plugin_install'))[0]?.manifest.server.url === 'https://example.org/mcp')
  await p.locator('.cal-way').nth(2).click(); const f = p.locator('dialog input'); await f.nth(0).fill('Bus times'); await f.nth(1).fill('Next buses'); await f.nth(2).fill('https://api.example.com/stops?name={stop}&n=3'); ok('it cannot be tried without an example', await p.getByRole('button', { name: 'Try it' }).isDisabled()); await f.nth(4).fill('Remera'); await p.getByRole('button', { name: 'Try it' }).click(); ok('trying shows the answer', (await p.locator('.pl-out').innerText()).includes('Remera')); await p.locator('dialog').getByRole('button', { name: 'Save' }).click()
  const m = (await calls(p, 'plugin_install')).at(-1).manifest; ok('the form makes a plugin', m.actions[0].request.query.name === '{stop}' && m.actions[0].request.query.n === '3' && m.actions[0].request.url === 'https://api.example.com/stops' && m.actions[0].required[0] === 'stop')
  await p.locator('.cal-way').nth(0).click(); await p.locator('dialog input').fill('maps'); await p.keyboard.press('Enter'); await p.locator('dialog .cal-found .btn').click(); ok('a found program needs a yes as well', (await p.locator('dialog').last().innerText()).includes('@example/maps@1.0.0')); await p.keyboard.press('Escape'); await p.keyboard.press('Escape')
  await done(p)
  const q = await open({ screen: 'assistant' }); await q.evaluate(() => window.__TAURI_INTERNALS__.invoke('plugin_add', { id: 'study' })); await q.fill('#composer', '/qu'); await q.waitForSelector('.slash'); await q.waitForTimeout(150); await q.keyboard.press('Enter'); ok('commands of plugins appear after a slash', (await q.inputValue('#composer')).startsWith('Test me on')); await done(q)
}
if (part('new')) { // languages
  const pack = readFileSync('languages/keys.txt', 'utf8'), n = (s) => { let h = 0x811c9dc5; for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 0x01000193) >>> 0; return h.toString(16).padStart(8, '0') }
  const make = (f) => pack.split('\n').filter(Boolean).map((k) => `${n(k)}\t${f(k)}`).join('\n')
  const p = await open({ packs_: { rw: make((k) => `«${k}»`), ar: make((k) => k.replace(/[A-Za-z]+(?![^{]*\})/g, 'كلمة')) } }); await p.evaluate(() => window.__fire('navigate', 'settings/general')); await p.getByRole('button', { name: /^Language/ }).click()
  ok('more than 200 languages are offered', (await p.locator('.lg-list button').count()) > 200); await p.getByLabel('Find a language').fill('ikinyarw'); await p.getByLabel('Find a language').fill('kinyarwanda'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Enter'); await p.waitForTimeout(400)
  ok('the language is stored', (await calls(p, 'settings_set')).some((c) => c.patch.language === 'rw')); ok('and everything is written anew', (await p.locator('.set-tabs').innerText()).includes('«Voice»') && (await p.evaluate(() => document.documentElement.lang)) === 'rw')
  const left = await p.evaluate(() => [...document.querySelectorAll('.settings b, .settings small, .settings h2, .nav span')].filter((e) => e.checkVisibility() && !e.children.length && /[a-z]{4}/.test(e.textContent) && !e.textContent.includes('«') && !e.closest('.lg-care,.profile')).map((e) => e.textContent)); ok('no text stays in English', !left.length, left.slice(0, 5).join(' | '))
  await p.getByRole('button', { name: /«Correct texts»/ }).click(); const line = p.locator('.lg-edit input').nth(1); await line.fill('Shakisha hose'); await p.keyboard.press('Enter'); ok('a text can be corrected', (await calls(p, 'language_correct'))[0]?.text === 'Shakisha hose'); await p.keyboard.press('Escape')
  await p.evaluate(() => window.__TAURI_INTERNALS__.invoke('settings_set', { patch: { language: 'ar' } })); await p.waitForTimeout(400); ok('Arabic is written from the right', await p.evaluate(() => getComputedStyle(document.querySelector('.settings')).direction === 'rtl' && document.documentElement.dataset.letters === 'joined'))
  for (const to of ['dashboard', 'assistant', 'system', 'activity', 'settings/plugins', 'view/calendar', 'view/setup']) { await p.evaluate((x) => window.__fire('navigate', x), to); await p.waitForTimeout(200); ok(`nothing sticks out in Arabic: ${to}`, await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1)) }
  await done(p)
  const q = await open({ firstRun: true, language: 'fr' }); await q.getByRole('button', { name: /^Langue/ }).click(); await q.getByLabel('Trouver une langue').fill('english'); await q.locator('.lg-list button').click(); await q.waitForTimeout(300); ok('the guide stays on its page when the language changes', await q.getByText('Welcome to NEXUS').isVisible()); await done(q)
}

// accessibility
const axeJobs = !part('axe') ? [] : [['dashboard', {}], ['assistant', { screen: 'assistant' }], ['system', { screen: 'system' }], ['activity', { screen: 'activity' }], ...['general', 'providers', 'local', 'appearance', 'cards', 'accessibility', 'voice', 'plugins', 'privacy', 'shortcuts', 'updates', 'about'].map((t) => [`settings-${t}`, {}, (p) => p.evaluate(() => {}).then(() => p.keyboard.press('Control+,')).then(() => p.locator(`#st-${t}`).click())]), ['workspace', {}, (p) => p.locator('.quick .link').click()], ['calendar', {}, (p) => p.locator('.quick .tile').nth(1).click()], ['palette', {}, (p) => p.keyboard.press('Control+k')], ...['dark', 'light'].flatMap((theme) => { const o = { settings: { theme } }, cal = async (p, tab) => { await p.keyboard.press('Control+Shift+D'); await p.locator('.cal-bar [role=tab]').nth(tab).click() }; return [[`setup ${theme}`, { ...o, noModel: true }], [`month ${theme}`, o, (p) => cal(p, 0)], [`week ${theme}`, o, (p) => cal(p, 1)], [`agenda ${theme}`, o, (p) => cal(p, 2)], [`event ${theme}`, o, async (p) => { await cal(p, 2); await p.locator('.cal-line').first().click() }], [`event form ${theme}`, o, async (p) => { await cal(p, 0); await p.locator('.cal-bar .primary').click() }], [`add calendar ${theme}`, o, async (p) => { await cal(p, 0); await p.locator('.cal-side > .btn').click(); await p.locator('.cal-way').nth(1).click() }], [`plugin maker ${theme}`, o, async (p) => { await p.keyboard.press('Control+,'); await p.locator('#st-plugins').click(); await p.locator('.cal-way').nth(2).click() }], [`languages ${theme}`, o, async (p) => { await p.keyboard.press('Control+,'); await p.getByRole('button', { name: /^Language/ }).click() }], [`corrections ${theme}`, { settings: { theme }, language: 'rw' }, async (p) => { await p.keyboard.press('Control+,'); await p.locator('.lg-care .btn').last().click() }]] }), ['briefing', {}, (p) => p.keyboard.press('Control+b')], ['cards', {}, (p) => p.keyboard.press('Alt+a')], ['connection', { ai: 'busy' }, (p) => p.locator('.head-pill').click()], ['card menu', {}, async (p) => { await p.locator('.card.cpu').hover(); await p.locator('.card.cpu .card-menu').click() }], ['tooltip', {}, async (p) => { await p.locator('.nav').nth(2).hover(); await p.waitForSelector('.tip') }], ['insights', {}, (p) => p.keyboard.press('Control+Shift+I')], ['focus', {}, (p) => p.keyboard.press('Control+Shift+F')], ['all shortcuts', {}, (p) => p.keyboard.press('Control+/')], ['help', {}, (p) => p.keyboard.press('F1')], ['guide', { firstRun: true }], ['guide look', { firstRun: true }, async (p) => { for (let i = 0; i < 3; i++) await p.getByRole('button', { name: 'Next' }).click() }], ['conversation with extras', { screen: 'assistant', suggestions: true }, async (p) => { await p.keyboard.press('Control+f'); await p.keyboard.type('python') }],
  ...['light', 'midnight'].flatMap((theme) => ['dashboard', 'assistant', 'system', 'activity', 'settings'].map((x) => [`${theme} ${x}`, { screen: x === 'settings' ? 'dashboard' : x, suggestions: true, settings: { theme } }, x === 'settings' ? (p) => p.keyboard.press('Control+,') : undefined])), ...['teal', 'green', 'violet', 'magenta', 'amber'].flatMap((accent) => ['dark', 'light'].map((theme) => [`${accent} ${theme}`, { screen: 'assistant', settings: { accent, theme } }])), ...['dashboard', 'assistant', 'system', 'activity'].map((screen) => [`large ${screen}`, { screen, settings: { textScale: 1.5, iconScale: 1.4 } }]), ['zoomed out dashboard', {}, async (p) => { await p.setViewportSize({ width: 3356, height: 1888 }) }], ['zoomed out system', { screen: 'system' }, async (p) => { await p.setViewportSize({ width: 3356, height: 1888 }) }], ...['redgreen', 'blueyellow'].map((colorVision) => [colorVision, { settings: { colorVision } }])]
await pool(axeJobs, async ([name, o, act]) => {
  const p = await open(o); if (act) await act(p); await p.waitForTimeout(250); await p.evaluate(axe)
  const r = await p.evaluate(() => window.axe.run(document, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] }))
  ok(`axe ${name}`, !r.violations.length, r.violations.map((v) => `\n   ${v.id} (${v.impact}) x${v.nodes.length}: ${v.nodes.slice(0, 4).map((n) => `${n.target} ${(n.any[0]?.message ?? '').slice(0, 130)}`).join(' | ')}`).join(''))
  await p.context().close()
})

// layout. Desktop builds zoom by window size, so the page sees window / zoom.
const zoom = (w, h) => Math.min(2.4, Math.max(0.84, Math.min(w / 1678, h / 937)))
const sizes = process.env.SIZES ? JSON.parse(process.env.SIZES) : [[420, 420], [480, 800], [640, 480], [760, 560], [1024, 600], [1100, 900], [1280, 720], [1366, 768], [1440, 900], [1536, 864], [1600, 900], [1920, 1080], [2560, 1440], [3840, 2160], [3440, 1440], [900, 560]]
// What a page sees at a zoom level is the window divided by it. The last entries change the text, the icons, the font or the cards.
const plain = process.env.SIZES ? sizes.map(([w, h]) => [w, h, 1, 1, {}]) : [...sizes.map(([w, h]) => [w, h, 1, 1, {}]), ...[1.25, 1.5, 1.75, 2].map((s) => [1920 / s, 1080 / s, s, 1, {}]),
  ...[0.5, 0.6, 0.7, 0.8, 0.9, 1.1, 1.25, 1.5, 2, 2.5, 3].map((x) => [1920, 1080, 1, x, {}]), ...[0.5, 0.75, 1.5, 2].map((x) => [1366, 768, 1, x, {}]), [2560, 1440, 1, 0.5, {}], [3440, 1440, 1, 0.6, {}], [900, 1400, 1, 0.8, {}]]
const looks = process.env.SIZES ? [] : [
  ...[0.8, 1.1, 1.2, 1.35, 1.5, 1.75, 2].map((textScale) => [1920, 1080, 1, 1, { textScale }]), ...[1.2, 1.5, 2].map((textScale) => [1366, 768, 1, 1, { textScale }]), ...[1.2, 1.5, 2].map((textScale) => [1920, 1080, 1, 0.6, { textScale }]), ...[1.5, 2].map((textScale) => [700, 900, 1, 1, { textScale }]),
  ...[0.8, 1.2, 1.4, 1.6].map((iconScale) => [1920, 1080, 1, 1, { iconScale }]), [1366, 768, 1, 1, { iconScale: 1.6 }], [1920, 1080, 1, 0.5, { iconScale: 1.6 }], [700, 900, 1, 1, { iconScale: 1.6 }],
  [1920, 1080, 1, 1, { textScale: 1.5, iconScale: 1.6 }], [1920, 1080, 1, 0.57, { textScale: 1.1, font: 'dyslexic' }], [1920, 1080, 1, 1, { textScale: 1.1, font: 'dyslexic' }], [1920, 1080, 1, 1, { textScale: 1.2, font: 'readable' }], [1920, 1080, 1, 1, { textScale: 1.3, language: 'fr' }], [1920, 1080, 1, 1, { largeTargets: true, textScale: 1.2 }],
  ...[{ hero: 'off' }, { feed: 'off' }, { timeline: 'off' }, { hero: 'off', feed: 'off' }, { cpu: 'off', memory: 'off' }, { cpu: 'off', memory: 'off', storage: 'off', battery: 'off' }, { monitor: 'off', recent: 'off' }, { reminders: 'on', notes: 'on', healthCard: 'on' }, { dashComposer: 'off', quick: 'off' }, { core: 'fold', stats: 'off', feedL: 'fold', live: 'off', info: 'off' }, { core: 'fold', stats: 'fold', actionsA: 'fold', saved: 'on', programs: 'on', drives: 'on', kinds: 'on', gauges: 'off', logsL: 'fold' }, { assistantSide: 'off', activitySide: 'off', history: 'off', hardware: 'off', logs: 'off', actComposer: 'off' }].map((cards) => [1920, 1080, 1, 1, { cards }]),
  // moved by the user
  ...[{ bar: { right: true }, flip: { assistant: true, activity: true } }, { bar: { free: { x: 0.1, y: 0.15, w: 0.17, h: 0.75 }, w: 420 } }, { bar: { w: 460 } }, { rows: { dashboard: [['hero', 'cpu', 'memory'], ['monitor', 'feed'], ['timeline', 'storage', 'battery', 'quick', 'recent']], system: [['history', 'gauges'], ['logs', 'live', 'info'], ['hardware', 'quickS']], assistant: [['actionsA'], ['stats'], ['core']] } },
    { floats: { quick: { x: 0.6, y: 0.5, w: 0.3, h: 0.35 }, hero: { x: 0, y: 0, w: 0.5, h: 0.3 }, live: { x: 0.4, y: 0.2, w: 0.4, h: 0.5 }, core: { x: 0.1, y: 0.1, w: 0.3, h: 0.5 }, feedL: { x: 0.2, y: 0.3, w: 0.3, h: 0.4 } } }].flatMap((layout) => [[1920, 1080, 1, 1, { layout }], [1366, 768, 1, 1, { layout }], [820, 900, 1, 1, { layout }], [1920, 1080, 1, 1, { layout, textScale: 1.3 }]]),
]
await pool(!part('layout') || process.env.LANGS ? [] : process.env.MOVED ? looks.filter((l) => l[4].layout) : [...plain, ...looks], async ([w, h, s, user, set]) => {
  const z = zoom(w, h) * user, v = { width: Math.round(w / z), height: Math.round(h / z) }
  for (const screen of ['dashboard', 'assistant', 'system', 'activity', 'settings']) {
    if (screen === 'settings' && user === 1 && !Object.keys(set).length) continue
    const p = await open({ screen: screen === 'settings' ? 'dashboard' : screen, globe: 'off', empty: v.width % 2 === 1 && !Object.keys(set).length, settings: set, language: set.language }, v)
    if (screen === 'settings') await p.keyboard.press('Control+,')
    await p.waitForTimeout(120)
    const r = await p.evaluate(() => {
      const out = [], W = innerWidth, H = innerHeight, own = document.documentElement.className
      if (document.documentElement.scrollWidth > W + 1) out.push('page overflows')
      const scrolls = (e) => { for (let a = e.parentElement; a; a = a.parentElement) { const c = getComputedStyle(a); if (/auto|scroll/.test(c.overflowY + c.overflowX)) return true } return false }
      const scroller = (e) => { for (let a = e.parentElement; a; a = a.parentElement) if (/auto|scroll/.test(getComputedStyle(a).overflowY)) return a; return null }
      const els = [...document.querySelectorAll('button,textarea,input,select,h1,h2')].filter((e) => e.checkVisibility?.({ opacityProperty: true }) && !e.closest('.skip'))
      for (const e of els) { const b = e.getBoundingClientRect(); if (b.width < 1 || scrolls(e)) continue; if (b.left < -2 || b.right > W + 2 || b.top < -2 || b.bottom > H + 2) out.push(`outside: ${e.className || e.tagName} ${Math.round(b.left)},${Math.round(b.top)}-${Math.round(b.right)},${Math.round(b.bottom)}`) }
      // nothing may spill out of its panel
      for (const e of document.querySelectorAll('main .spark, main .gauge, main .chart, main .tile, main .hw-ic, main .stat-ic, main .stat-list b, main .meter, main .sys-info dd, main .empty, main .legend, main .recent li, main .feed-list li, main .logs li, main .xcard .panel-head, main .panel-head h2, main .hero-tx h1, main .hero-state span')) { if (e.closest('.lines')) continue; const q = e.closest('.panel, .timeline'), a = e.getBoundingClientRect(), c = q.getBoundingClientRect(); if (a.width && (a.bottom > c.bottom + 1 || a.right > c.right + 1)) out.push(`spills out: ${e.className || e.tagName} by ${Math.round(Math.max(a.bottom - c.bottom, a.right - c.right))}px in ${q.className}`) }
      // round icons and the lines beside them may not run into each other
      for (const sel of ['.feed-list li .ring', '.recent li .conv-ic', '.lines .ring', '.sys-hw .hw-ic', '.stat-ic', '.conv-list .conv-ic', '.tile .tile-ic']) { const l = [...document.querySelectorAll(sel)].map((e) => e.getBoundingClientRect()).filter((x) => x.width); for (let i = 1; i < l.length; i++) if (Math.abs(l[i].left - l[i - 1].left) < 2 && l[i].top < l[i - 1].bottom - 1 && l[i].top > l[i - 1].top) { out.push(`icons overlap: ${sel}`); break } }
      // the greeting and the state below it
      const htx = document.querySelector('.hero-tx p'), hst = document.querySelector('.hero-state'); if (htx && hst && htx.getBoundingClientRect().height && htx.getBoundingClientRect().bottom > hst.getBoundingClientRect().top + 1) out.push('greeting covers the state')
      // text beside text on one line
      for (const box of document.querySelectorAll('main .panel-head, main .screen-head, main .timeline header, .head-right, main .mon-key li, main .meter, main .logs li, main .legend li, main .composer .voice-box, main .keys-row, main .card header')) { if (!box.checkVisibility()) continue; const kids = [...box.children].filter((e) => !e.matches('svg.head-line, .head-line, .bar, .card-menu') && e.checkVisibility()).map((e) => [e, e.getBoundingClientRect()]).filter(([, x]) => x.width > 1); for (let i = 0; i < kids.length; i++) for (let j = i + 1; j < kids.length; j++) { const [a, x] = kids[i], [c, y] = kids[j], ox = Math.min(x.right, y.right) - Math.max(x.left, y.left), oy = Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top); if (ox > 1.5 && oy > 3) out.push(`collision in ${box.className}: ${a.className || a.tagName} / ${c.className || c.tagName} ${Math.round(ox)}px`) } }
      // from a 1280 x 720 screen upwards every main screen fits without scrolling
      if (!/\bw1250\b|\bh760\b/.test(own) && W >= 1500 && H >= 850) for (const e of document.querySelectorAll('.app *')) if (!e.matches('.stream,.thread,.conv-list,textarea,.set-body,.set-body *,.xlist,.xtable,.xbars,.xdrives,.timeline ol') && !(e.matches('.sys,.dash-grid') && document.querySelector('.r4,.more-row,.own')) && /auto|scroll/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1 && !document.documentElement.dataset.icons && !own.includes('h925')) out.push(`stray scrollbar: ${e.className || e.tagName} ${e.scrollHeight - e.clientHeight}px`)
      const panels = [...document.querySelectorAll('main .panel, main .timeline, main .composer, .side')].filter((e) => e.checkVisibility() && !e.closest('dialog, .float-card, .bar-free > .side'))
      for (let i = 0; i < panels.length; i++) for (let j = i + 1; j < panels.length; j++) { const a = panels[i], c = panels[j]; if (a.contains(c) || c.contains(a)) continue; const x = a.getBoundingClientRect(), y = c.getBoundingClientRect(); const ox = Math.min(x.right, y.right) - Math.max(x.left, y.left), oy = Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top); const notch = [a, c].some((q) => q.matches('.timeline')) && [a, c].some((q) => q.matches('.feed')); if (ox > 3 && oy > 3 && !notch) { if (scroller(a) === scroller(c)) out.push(`overlap: ${a.className} / ${c.className} ${Math.round(ox)}x${Math.round(oy)}`) } }
      for (const e of document.querySelectorAll('.tile-tx,.panel-head h2,.timeline h2,.card h2,.mon-key b,.stat-list b,.meter b,.g-text span,.big-detail,.timeline em,.nav span,.head-pill,.set-tabs span,.set-row b,.btn')) if (e.checkVisibility() && e.scrollWidth > e.clientWidth + 1 && e.clientWidth) out.push(`cut text: ${e.textContent}`)
      // room to spare must not end in one narrow column
      const b = document.querySelector('.set-cols'); if (b && W > 2300 && !own.includes('w1660')) { const r = Math.max(...[...b.children].map((e) => e.getBoundingClientRect().right)); if (r < b.getBoundingClientRect().left + b.clientWidth * 0.45) out.push('settings use only part of the width') }
      return [...new Set(out)]
    })
    ok(`layout ${Math.round(w * s)}x${Math.round(h * s)} @${s * 100}% zoom ${user} ${JSON.stringify(set)} ${screen}`, !r.length, r.slice(0, 5).join(' | '))
    if (process.env.SHOTS) await p.screenshot({ path: `tests/visual/out/size-${Math.round(w)}x${Math.round(h)}-${user}-${JSON.stringify(set).replace(/[^\w.]+/g, '_').slice(0, 60)}-${screen}.png` })
    await p.context().close()
  }
})

// texts far longer than their place, on every screen, in every settings page and in the windows
const CARD = '.panel,.bubble,.me,.card,.xcard,.timeline,.ev-card,.tile,.conv,.toast,.prov,.composer,.act-group,.tools li,.msg-err,.set-row,.talk-win,.picker-pop,.rec,.upd,.release,.rows li,.attached li,.dialog-in,.pv-info,.pv-paper,.pv-slide,.pv-arc,.pv-data footer,.meet-lines p,.file-look,.me-tx,.md-card,.pill,.btn'
const spilled = (p) => p.evaluate((CARD) => {
  const out = new Set(), name = (e) => `${e.tagName.toLowerCase()}${typeof e.className === 'string' && e.className ? `.${e.className.trim().split(/\s+/).join('.')}` : ''}`
  if (document.documentElement.scrollWidth > innerWidth + 1) out.add('page is wider than the window')
  const root = document.querySelector('dialog[open]:last-of-type') ?? document.body
  for (const e of root.querySelectorAll('*')) {
    if (e.closest('svg') && e.tagName !== 'svg' || !e.checkVisibility?.({ opacityProperty: true }) || e.closest('.sr,.skip,.tip')) continue
    const r = e.getBoundingClientRect(); if (r.width < 2 || r.height < 2) continue
    // Whatever a box in between cuts off or scrolls does not leave the card.
    for (let a = e.parentElement; a; a = a.parentElement) {
      const c = getComputedStyle(a), q = a.getBoundingClientRect(), clips = /hidden|clip|auto|scroll/.test(c.overflowX)
      if (a.matches(CARD) && (r.right > q.right + 1.5 || r.left < q.left - 24)) { out.add(`${name(e)} leaves ${name(a)} by ${Math.round(Math.max(r.right - q.right, q.left - r.left))}px`); break }
      if (clips || c.position === 'fixed' || a === root) break
    }
    // Text that is cut off must say so with dots, except where it scrolls or wraps.
    if (e.children.length === 0 && e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0) { const c = getComputedStyle(e); if (c.overflowX === 'hidden' && c.textOverflow !== 'ellipsis' && !e.matches('textarea,input,select')) out.add(`${name(e)} is cut without dots`) }
  }
  // Where something can really be seen: its box, and texts and parts that stick out of it.
  const extent = (e) => {
    const q = e.getBoundingClientRect(), all = [q]
    if (!/hidden|clip|auto|scroll/.test(getComputedStyle(e).overflowX)) for (const n of e.childNodes) {
      if (n.nodeType === 3 && n.data.trim()) { const x = document.createRange(); x.selectNodeContents(n); all.push(x.getBoundingClientRect()) }
      if (n.nodeType === 1 && n.getBoundingClientRect().width && !n.matches('svg,.picker-pop,.sr') && getComputedStyle(n).position !== 'fixed') all.push(extent(n))
    }
    return { left: Math.min(...all.map((x) => x.left)), right: Math.max(...all.map((x) => x.right)), top: q.top, bottom: q.bottom }
  }
  for (const box of root.querySelectorAll('.panel-head,.screen-head,.timeline header,.head-right,.meter,.voice-box,.keys-row,.card header,.msg header,.side-foot,.dialog-head,.dialog-foot,.tools li,.set-row,.status-rows li,.bubble footer')) {
    if (!box.checkVisibility()) continue
    const kids = [...box.children].filter((e) => !e.matches('svg.head-line,.bar,.card-menu,.msg-menu') && e.checkVisibility()).map((e) => [e, extent(e)]).filter(([, q]) => q.right - q.left > 1)
    for (let i = 0; i < kids.length; i++) for (let j = i + 1; j < kids.length; j++) { const [a, x] = kids[i], [c, y] = kids[j]; if (Math.min(x.right, y.right) - Math.max(x.left, y.left) > 2 && Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top) > 3) out.add(`${name(a)} runs into ${name(c)} in ${name(box)}`) }
  }
  return [...out]
}, CARD)
const tabs = ['general', 'providers', 'local', 'appearance', 'cards', 'accessibility', 'voice', 'plugins', 'privacy', 'monitor', 'shortcuts', 'updates', 'about']
const go = (to) => (p) => p.evaluate((to) => window.__fire('navigate', to), to)
const chat = async (p) => { await go('assistant')(p); await p.waitForTimeout(120) }
const views = [...['dashboard', 'assistant', 'system', 'activity'].map((s) => [s, go(s)]), ...tabs.map((t) => [`settings ${t}`, go(`settings/${t}`)]), ...['tasks', 'reminders', 'notes', 'prompts', 'workflows', 'documents', 'saved', 'briefing', 'insights', 'health', 'cheatSheet', 'help', 'cards', 'processes', 'disks', 'network', 'battery', 'logs', 'calendar', 'focus', 'news', 'status', 'conversations', 'info', 'temperature', 'compare', 'updates'].map((v) => [`window ${v}`, go(`view/${v}`)]),
  ['window setup', go('view/setup')], ...[1, 2].map((i) => [`calendar view ${i}`, async (p) => { await go('view/calendar')(p); await p.locator('.cal-bar [role=tab]').nth(i).click({ timeout: 2000 }) }]), ['calendar event', async (p) => { await go('view/calendar')(p); await p.locator('.cal-bar [role=tab]').nth(2).click({ timeout: 2000 }); await p.locator('.cal-line').first().click({ timeout: 2000 }) }], ['calendar form', async (p) => { await go('view/calendar')(p); await p.locator('.cal-bar .primary').click({ timeout: 2000 }) }], ['calendar import', async (p) => { await go('view/calendar')(p); await p.locator('.cal-side > .btn').click({ timeout: 2000 }); await p.locator('.cal-way').first().click({ timeout: 2000 }) }], ['plugin details', async (p) => { await go('settings/plugins')(p); await p.locator('.pl-own .link').first().click({ timeout: 2000 }) }], ['languages', async (p) => { await go('settings/general')(p); await p.locator('.set-row .btn').first().click({ timeout: 2000 }) }],
  ['permission', async (p) => { await chat(p); await p.evaluate(() => window.__fire('approval', { id: 7, conversationId: 5, tool: 'x', title: 'Press a button or link', risk: 'act', preview: 'x'.repeat(400), reason: 'y'.repeat(300), remember: 'group' })) }, (p) => p.evaluate(() => window.__fire('approval-closed', 7))],
  ['models', async (p) => { await chat(p); await p.locator('.pill.model').click({ timeout: 2000 }) }], ['message', (p) => p.evaluate(() => window.__fire('reminder', { text: 'z'.repeat(300) }))],
  ...['pdf', 'table', 'word', 'slides', 'picture', 'code', 'archive', 'recording'].map((n, i) => [`file ${n}`, async (p) => { await chat(p); await p.locator('.me .file-look').nth(i).click({ timeout: 2000 }); await p.waitForTimeout(350) }]),
  ['meeting', async (p) => { await p.evaluate(() => window.__fire('navigate', 'view/meeting')); await p.getByRole('button', { name: /Start taking notes|Commencer/ }).click({ timeout: 2000 }) }, (p) => p.evaluate(() => window.__TAURI_INTERNALS__.invoke('meeting_do', { what: 'discard' }))],
  ['sidebar over the page', async (p) => { await chat(p); await p.locator('.side-toggle').click({ timeout: 2000 }); await p.mouse.move(700, 400); await p.waitForTimeout(350); const n = await p.locator('.side').boundingBox(); if (n && n.height > n.width) await p.mouse.move(n.x + 30, n.y + 300); await p.waitForTimeout(600) }]]
const opened = new Set()
const spillSizes = [[1678, 937, {}], [1366, 768, {}], [1100, 800, {}], [820, 900, {}], [430, 700, {}], [3000, 1700, {}], [1678, 937, { textScale: 1.5 }], [1678, 937, { language: 'fr', textScale: 1.2 }]]
// LANGS=de,ar looks at the same windows in the languages of the folder languages, with ordinary contents.
const tongues = (process.env.LANGS ?? '').split(',').filter(Boolean), packOf = (c) => ({ [c]: readFileSync(`languages/${c}.tsv`, 'utf8') })
await pool(!part('spill') ? [] : tongues.length ? tongues.flatMap((language) => [[1678, 937, { language }], [1366, 768, { language }], [820, 900, { language }], [430, 700, { language }]]) : spillSizes, async ([w, h, set]) => {
  const p = await open({ long: !tongues.length, packs_: tongues.length ? packOf(set.language) : undefined, globe: 'off', language: set.language, settings: { ...set, railHover: true, cards: { reminders: 'on', notes: 'on', healthCard: 'on', programs: 'on', drives: 'on', saved: 'on', kinds: 'on' } } }, { width: w, height: h })
  // The outline of the timeline follows the first scrollbar, which a slow computer shows late.
  await p.waitForFunction(() => { const n = document.querySelector('.notch'), t = document.querySelector('.timeline'); return !n || Math.abs(n.getAttribute('width') - t.clientWidth) < 2 }, null, { timeout: 20_000 }).catch(() => {}); await p.waitForTimeout(600)
  for (const [name, act, undo] of views) {
    try { await act(p); opened.add(name) } catch { /* not every button exists at every size */ }
    await p.waitForTimeout(170); const r = await spilled(p)
    ok(`long texts ${w}x${h} ${JSON.stringify(set)} ${name}`, !r.length && !p.errors.length, [...r, ...p.errors].slice(0, 5).join(' | '))
    if (process.env.SHOTS) await p.screenshot({ path: `tests/visual/out/long-${w}-${JSON.stringify(set).replace(/\W+/g, '_')}-${name.replace(/ /g, '-')}.png` })
    if (undo) await undo(p); for (let k = 0; k < 3 && (await p.locator('dialog[open],.picker-pop').count()); k++) await p.keyboard.press('Escape')
  }
  await p.context().close()
})
if (part('spill') && !tongues.length) for (const [name] of views) ok(`the view “${name}” could be opened`, opened.has(name))
await b.close()
console.log(`${pass} passed, ${bad.length} failed`)
process.exitCode = bad.length ? 1 : 0
