// Interface tests against fixture data: interactions, accessibility (axe) and layout at every supported size.
// Usage: node tests/visual/ui.mjs [--url http://localhost:5317]
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from './fixture.js'
const i = process.argv.indexOf('--url'), url = i > 0 ? process.argv[i + 1] : 'http://localhost:5317'
const axe = readFileSync('node_modules/axe-core/axe.min.js', 'utf8')
const b = await chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'], channel: 'msedge', args: ['--use-fake-ui-for-media-stream', '--use-fake-device-for-media-stream'] })
let pass = 0; const bad = []
const ok = (name, v, info = '') => { if (v) pass++; else { bad.push(name); console.log('FAIL', name, info) } }
const open = async (o = {}, viewport = { width: 1678, height: 937 }, deviceScaleFactor = 1) => {
  const c = await b.newContext({ viewport, deviceScaleFactor }), p = await c.newPage()
  p.errors = []
  p.on('pageerror', (e) => p.errors.push(e.message))
  await p.addInitScript(installFixture, o)
  await p.goto(url)
  await p.waitForSelector('.app main')
  // Clicks and keys wait behind the opening screen, for a person as well.
  await p.waitForFunction(() => !document.querySelector('.splash'))
  return p
}
const calls = (p, n) => p.evaluate((n) => window.__calls.filter((c) => c[0] === n).map((c) => c[1]), n)
const done = async (p) => { ok('no page errors', !p.errors.length, p.errors.join('; ')); await p.context().close() }

{ // navigation, keyboard, search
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
  for (const n of ['General', 'AI Providers', 'Local Models', 'Appearance', 'Accessibility', 'Voice', 'Privacy and Security', 'System Monitor', 'Keyboard Shortcuts', 'Updates', 'About']) { await p.getByRole('tab', { name: n, exact: true }).click(); await p.waitForTimeout(60); ok(`settings: ${n}`, (await p.locator('.set-body').innerText()).length > 40) }
  await p.getByRole('tab', { name: 'Keyboard Shortcuts' }).click(); await p.locator('.keycap').first().click(); await p.keyboard.press('Control+l'); ok('shortcut conflict is reported', await p.locator('.warn-line').isVisible())
  await done(p)
}
{ // first run: guide, tour, settings
  const p = await open({ noModel: true, screen: 'assistant', firstRun: true }); ok('guide on first run', await p.locator('.guide').isVisible())
  await p.getByLabel('Your name').fill('Alex'); await p.waitForTimeout(500); ok('name is saved while typing', (await calls(p, 'settings_set')).some((c) => c.patch.userName === 'Alex'))
  await p.getByRole('button', { name: 'Next' }).click(); await p.getByRole('radio', { name: /Use a local model/ }).click(); for (let i = 0; i < 3; i++) await p.getByRole('button', { name: 'Next' }).click()
  await p.getByRole('button', { name: 'Take the tour' }).click(); ok('tour starts', await p.locator('.tour-card').isVisible()); let n = 0; while (await p.locator('.tour-card').count() && n++ < 12) await p.locator('.tour-card .primary').click()
  ok('tour visits the interface and ends', n >= 6); ok('then leads to local models', await p.locator('.recs').isVisible()); ok('the guide is not shown again', (await calls(p, 'settings_set')).some((c) => c.patch.firstRunDone))
  await done(p)
}
{ // opening screen and news
  const p = await b.newContext({ viewport: { width: 1678, height: 937 } }).then((c) => c.newPage()); p.errors = []; p.on('pageerror', (e) => p.errors.push(e.message))
  await p.addInitScript(installFixture, { splash: true, settings: { animations: true, reducedMotion: 'off', seenVersion: '' } }); await p.goto(url); await p.waitForSelector('.splash'); ok('opening screen', true)
  // Counted from the moment everything is loaded, so that a slow computer does not fail the test.
  await p.waitForSelector('.app main', { state: 'attached' }); const t0 = Date.now(); await p.waitForSelector('.splash', { state: 'detached' }); ok('opening screen is short', Date.now() - t0 < 3500, `${Date.now() - t0} ms`); await p.waitForSelector('.news'); ok('news after an update', true); await p.keyboard.press('Escape'); await done(p)
}
const PIC = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg=='
{ // name and picture everywhere, at once
  const p = await open({ screen: 'assistant', pick: PIC }); ok('without a name it says YOU', (await p.locator('.me header b').innerText()) === 'YOU')
  await p.keyboard.press('Control+,'); await p.locator('#st-general').click(); await p.getByLabel('Your name').fill('Alex'); await p.waitForTimeout(500)
  await p.locator('.profile-pic').click(); await p.waitForSelector('.crop-view img'); await p.getByRole('button', { name: 'Use this picture' }).click(); await p.waitForSelector('.head-me img')
  ok('a small picture is stored', (await calls(p, 'avatar_set'))[0].data.startsWith('data:image/webp')); await p.keyboard.press('Control+2')
  ok('name in the conversation', (await p.locator('.me header b').innerText()) === 'Alex'); ok('picture in the conversation', await p.locator('.me-ic img').isVisible()); ok('greeting uses the name', (await p.locator('.hello').innerText()).includes('Alex'))
  await p.keyboard.press('Control+4'); ok('name and picture in the activity', (await p.locator('.ev.user').first().innerText()).includes('Alex') && (await p.locator('.ev.user img').count()) > 0); await p.keyboard.press('Control+1'); ok('name on the dashboard', (await p.locator('#hero-h').innerText()).includes('Alex'))
  await p.evaluate(() => window.__fire('settings', { ...window.__calls.length && {}, userName: 'Other', language: 'en', shortcuts: {}, quickCommands: [], cloudVoices: {}, theme: 'dark', accent: 'blue', accentHue: 0, reducedMotion: 'on', glow: 1, textScale: 1, lineSpacing: 1, uiScale: 1 })); await p.keyboard.press('Control+2'); await p.waitForTimeout(80)
  ok('a change from another window arrives', (await p.locator('.head-me').getAttribute('aria-label')).includes('Other')); await done(p)
}
{ // voice: assistant switch, online speech, conversation
  const p = await open({ screen: 'assistant', hears: 'Google Gemini', settings: { speakReplies: false, autoSend: false } })
  await p.evaluate(() => {
    window.__played = 0
    window.Audio = class { constructor() { this.playbackRate = 1 } play() { window.__played++; setTimeout(() => this.onended?.(), window.__len ?? 30); return Promise.resolve() } pause() {} }
    const i = window.__TAURI_INTERNALS__, old = i.invoke
    i.invoke = async (c, a) => { if (c === 'speech_say') { window.__calls.push([c, a]); return new ArrayBuffer(500) } if (c === 'voice_transcribe') return 'What is on my list?'; return old(c, a) }
  })
  const sw = p.locator('.composer.assistant .switch'); await sw.click(); ok('voice can be switched on in the assistant', (await calls(p, 'settings_set')).some((c) => c.patch.speakReplies === true) && (await sw.getAttribute('aria-checked')) === 'true')
  await p.keyboard.press('Control+Shift+R'); await p.waitForFunction(() => window.__played > 1); ok('the reply is spoken online in pieces', (await calls(p, 'speech_say')).length > 1); await p.keyboard.press('Control+Shift+R')
  await p.keyboard.press('Control+Shift+M'); await p.waitForSelector('.talk.listening'); await p.waitForTimeout(700); await p.evaluate(() => document.querySelector('.talk.listening .talk-orb')?.click()); await p.waitForFunction(() => window.__calls.some((c) => c[0] === 'chat_send')); ok('a spoken question is sent', (await calls(p, 'chat_send'))[0].args.text === 'What is on my list?')
  await p.waitForTimeout(60); await p.evaluate(() => { window.__len = 700; window.__finish() }); await p.waitForSelector('.talk.speaking'); ok('the answer is spoken', true); await p.waitForSelector('.talk.listening'); ok('then it listens again', true); await p.keyboard.press('Escape'); ok('Escape ends the conversation', (await p.locator('.talk').count()) === 0)
  await done(p)
}
{ // a reply that is complete before its new conversation has opened
  const p = await open({ screen: 'assistant', instant: true, settings: { speakReplies: true } }); await p.evaluate(() => { window.__seen = []; window.addEventListener('nexus-reply', (e) => window.__seen.push(e.detail.content)) })
  await p.keyboard.press('Control+n'); await p.waitForTimeout(80); await p.fill('#composer', 'Fast'); await p.keyboard.press('Enter'); await p.waitForTimeout(150); ok('a very quick reply is still announced and spoken', (await p.evaluate(() => window.__seen)).join() === 'Quick reply.' && (await calls(p, 'speech_say')).length === 1); await done(p)
}
{ // slash commands, find, private chat, stars, follow-ups
  const p = await open({ screen: 'assistant', suggestions: true })
  await p.fill('#composer', '/rem'); ok('commands after a slash', (await p.locator('.slash li').count()) === 2); await p.keyboard.press('Enter'); ok('Enter chooses instead of sending', (await p.inputValue('#composer')).startsWith('/remind') && !(await calls(p, 'chat_send')).length); await p.fill('#composer', '')
  await p.keyboard.press('Control+f'); await p.keyboard.type('python'); await p.waitForTimeout(100); ok('find marks a message', (await p.locator('.found').count()) === 1 && (await p.locator('.find small').innerText()) === '1 / 2'); await p.keyboard.press('Escape'); ok('find closes', !(await p.locator('.find').count()))
  await p.locator('.msg.bot:not(.hello) .msg-menu').click(); await p.getByRole('menuitem', { name: 'Save message' }).click(); ok('save a message', (await calls(p, 'message_star'))[0]?.on === true)
  await p.locator('.follow button', { hasText: 'Turn into tasks' }).click(); await p.getByRole('button', { name: 'Add tasks' }).click(); await p.waitForTimeout(80); ok('a list becomes tasks', (await calls(p, 'task_add')).length === 4)
  await p.keyboard.press('Control+Shift+N'); await p.waitForTimeout(120); await p.fill('#composer', 'secret'); await p.keyboard.press('Enter'); await p.waitForTimeout(80); ok('private chat', (await calls(p, 'chat_send'))[0]?.args.private === true)
  await done(p)
}
{ // zoom, themes, sidebar, focus session, shortcuts overview, quick commands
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
{ // updates
  const p = await open({ updateReady: '9.9.9' }); await p.locator('.update-pill').click(); await p.getByRole('button', { name: 'Restart and install' }).click(); ok('a prepared update installs with one click', (await calls(p, 'update_install')).length === 1); await done(p)
}
{ // action permissions by group
  const p = await open(); await p.keyboard.press('Control+,'); await p.locator('#st-privacy').click(); await p.locator('.act-group summary').nth(1).click(); await p.locator('.act-group[open] select').first().selectOption('allow'); ok('a group gets one permission', (await calls(p, 'settings_set')).some((c) => c.patch.toolPermissions?.open_application === 'allow')); await p.getByLabel('Find an action').fill('recycle'); ok('actions can be searched', (await p.locator('.act-group').count()) === 1); await done(p)
}

// accessibility
for (const [name, o, act] of [['dashboard', {}], ['assistant', { screen: 'assistant' }], ['system', { screen: 'system' }], ['activity', { screen: 'activity' }], ...['general', 'providers', 'local', 'appearance', 'accessibility', 'voice', 'privacy', 'shortcuts', 'updates', 'about'].map((t) => [`settings-${t}`, {}, (p) => p.evaluate(() => {}).then(() => p.keyboard.press('Control+,')).then(() => p.locator(`#st-${t}`).click())]), ['workspace', {}, (p) => p.locator('.quick .link').click()], ['calendar', {}, (p) => p.locator('.quick .tile').nth(1).click()], ['palette', {}, (p) => p.keyboard.press('Control+k')], ['briefing', {}, (p) => p.keyboard.press('Control+b')], ['insights', {}, (p) => p.keyboard.press('Control+Shift+I')], ['focus', {}, (p) => p.keyboard.press('Control+Shift+F')], ['all shortcuts', {}, (p) => p.keyboard.press('Control+/')], ['help', {}, (p) => p.keyboard.press('F1')], ['guide', { firstRun: true }], ['guide look', { firstRun: true }, async (p) => { for (let i = 0; i < 3; i++) await p.getByRole('button', { name: 'Next' }).click() }], ['conversation with extras', { screen: 'assistant', suggestions: true }, async (p) => { await p.keyboard.press('Control+f'); await p.keyboard.type('python') }],
  ...['light', 'midnight'].flatMap((theme) => ['dashboard', 'assistant', 'system', 'activity', 'settings'].map((x) => [`${theme} ${x}`, { screen: x === 'settings' ? 'dashboard' : x, suggestions: true, settings: { theme } }, x === 'settings' ? (p) => p.keyboard.press('Control+,') : undefined])), ...['teal', 'green', 'violet', 'magenta', 'amber'].flatMap((accent) => ['dark', 'light'].map((theme) => [`${accent} ${theme}`, { screen: 'assistant', settings: { accent, theme } }])), ...['redgreen', 'blueyellow'].map((colorVision) => [colorVision, { settings: { colorVision } }])]) {
  const p = await open(o); if (act) await act(p); await p.waitForTimeout(250); await p.evaluate(axe)
  const r = await p.evaluate(() => window.axe.run(document, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] }))
  ok(`axe ${name}`, !r.violations.length, r.violations.map((v) => `\n   ${v.id} (${v.impact}) x${v.nodes.length}: ${v.nodes.slice(0, 4).map((n) => `${n.target} ${(n.any[0]?.message ?? '').slice(0, 130)}`).join(' | ')}`).join(''))
  await p.context().close()
}

// layout. Desktop builds zoom by window size, so the page sees window / zoom.
const zoom = (w, h) => Math.min(2.4, Math.max(0.84, Math.min(w / 1678, h / 937)))
const sizes = process.env.SIZES ? JSON.parse(process.env.SIZES) : [[420, 420], [480, 800], [640, 480], [760, 560], [1024, 600], [1100, 900], [1280, 720], [1366, 768], [1440, 900], [1536, 864], [1600, 900], [1920, 1080], [2560, 1440], [3840, 2160], [3440, 1440], [900, 560]]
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
