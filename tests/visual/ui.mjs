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
  await p.goto(url)
  await p.waitForSelector('.app main')
  // Clicks and keys wait behind the opening screen, for a person as well.
  await p.waitForFunction(() => !document.querySelector('.splash'))
  return p
}
const calls = (p, n) => p.evaluate((n) => window.__calls.filter((c) => c[0] === n).map((c) => c[1]), n)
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
  await p.getByRole('button', { name: 'Next' }).click(); await p.getByRole('radio', { name: /Use a local model/ }).click(); for (let i = 0; i < 3; i++) await p.getByRole('button', { name: 'Next' }).click()
  await p.getByRole('button', { name: 'Take the tour' }).click(); ok('tour starts', await p.locator('.tour-card').isVisible()); let n = 0; while (await p.locator('.tour-card').count() && n++ < 12) await p.locator('.tour-card .primary').click()
  ok('tour visits the interface and ends', n >= 6); ok('then leads to local models', await p.locator('.recs').isVisible()); ok('the guide is not shown again', (await calls(p, 'settings_set')).some((c) => c.patch.firstRunDone))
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
if (part('use')) { // voice: assistant switch, online speech, conversation
  const p = await open({ screen: 'assistant', hears: 'Google Gemini', settings: { speakReplies: false, autoSend: false } })
  await p.evaluate(() => {
    window.__played = 0
    window.Audio = class { constructor() { this.playbackRate = 1 } play() { window.__played++; setTimeout(() => this.onended?.(), window.__len ?? 30); return Promise.resolve() } pause() {} }
    const i = window.__TAURI_INTERNALS__, old = i.invoke
    i.invoke = async (c, a) => { if (c === 'speech_say') { window.__calls.push([c, a]); return new ArrayBuffer(500) } if (c === 'voice_transcribe') return 'What is on my list?'; return old(c, a) }
  })
  const sw = p.locator('.composer.assistant .switch'); await sw.click(); ok('voice can be switched on in the assistant', (await calls(p, 'settings_set')).some((c) => c.patch.speakReplies === true) && (await sw.getAttribute('aria-checked')) === 'true')
  await p.keyboard.press('Control+Shift+R'); await p.waitForFunction(() => window.__played > 1); ok('the reply is spoken online in pieces', (await calls(p, 'speech_say')).length > 1); await p.keyboard.press('Control+Shift+R')
  await p.keyboard.press('Control+Shift+M'); await p.waitForSelector('.talk.listening'); await p.waitForTimeout(700); await p.waitForFunction(() => { document.querySelector('.talk.listening .talk-orb')?.click(); return window.__calls.some((c) => c[0] === 'chat_send') }, null, { polling: 300 }); ok('a spoken question is sent', (await calls(p, 'chat_send'))[0].args.text === 'What is on my list?')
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
    i.invoke = async (c, a) => { if (c === 'speech_say') { window.__say.push(a.text); await new Promise((r) => { window.__voice = r }); return new ArrayBuffer(500) } return old(c, a) }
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
  const p = await open({ screen: 'assistant', suggestions: true }); await p.evaluate(() => { window.__mod = (f) => import(performance.getEntriesByType('resource').find((r) => r.name.includes(f)).name) }); const keys = await p.evaluate(async () => { const { COMMANDS } = await window.__mod('/src/lib/commands.ts'); return Object.entries(COMMANDS).filter(([, c]) => !c.global).map(([id]) => id) })
  const map = await p.evaluate(async () => (await window.__mod('/src/store/app.ts')).useApp.getState().settings.shortcuts); let n = 0
  for (const id of keys) {
    if (!map[id]) { ok(`${id} has keys`, false); continue }
    await p.evaluate(async (id) => { const { COMMANDS } = await window.__mod('/src/lib/commands.ts'), { useApp } = await window.__mod('/src/store/app.ts'); const s = useApp.getState(); s.set({ modals: [], tour: false, find: null }); if (!COMMANDS[id].__run) { COMMANDS[id].__run = COMMANDS[id].run; COMMANDS[id].run = () => { window.__ran = id; COMMANDS[id].__run() } } window.__ran = '' ; if (s.screen !== 'assistant') s.go('assistant') }, id)
    await p.waitForTimeout(25); await p.keyboard.press(map[id].replace('Ctrl', 'Control').replace(/^(.*)\+(\w)$/, (_, a, b) => `${a}+${/[A-Z]/.test(b) && !a.includes('Shift') ? b.toLowerCase() : b}`)); await p.waitForTimeout(25)
    const ran = await p.evaluate(() => window.__ran); if (ran === id) n++; else ok(`${map[id]} runs ${id}`, false, ran); if (await p.locator('.fatal').count()) { ok(`${id} breaks nothing`, false); break }
    if (await p.locator('.talk').count()) await p.keyboard.press('Escape')
  }
  ok(`${n} shortcuts work`, n === keys.length && n >= 100); await done(p)
}

// accessibility
const axeJobs = !part('axe') ? [] : [['dashboard', {}], ['assistant', { screen: 'assistant' }], ['system', { screen: 'system' }], ['activity', { screen: 'activity' }], ...['general', 'providers', 'local', 'appearance', 'cards', 'accessibility', 'voice', 'privacy', 'shortcuts', 'updates', 'about'].map((t) => [`settings-${t}`, {}, (p) => p.evaluate(() => {}).then(() => p.keyboard.press('Control+,')).then(() => p.locator(`#st-${t}`).click())]), ['workspace', {}, (p) => p.locator('.quick .link').click()], ['calendar', {}, (p) => p.locator('.quick .tile').nth(1).click()], ['palette', {}, (p) => p.keyboard.press('Control+k')], ['briefing', {}, (p) => p.keyboard.press('Control+b')], ['cards', {}, (p) => p.keyboard.press('Alt+a')], ['connection', { ai: 'busy' }, (p) => p.locator('.head-pill').click()], ['card menu', {}, async (p) => { await p.locator('.card.cpu').hover(); await p.locator('.card.cpu .card-menu').click() }], ['tooltip', {}, async (p) => { await p.locator('.nav').nth(2).hover(); await p.waitForSelector('.tip') }], ['insights', {}, (p) => p.keyboard.press('Control+Shift+I')], ['focus', {}, (p) => p.keyboard.press('Control+Shift+F')], ['all shortcuts', {}, (p) => p.keyboard.press('Control+/')], ['help', {}, (p) => p.keyboard.press('F1')], ['guide', { firstRun: true }], ['guide look', { firstRun: true }, async (p) => { for (let i = 0; i < 3; i++) await p.getByRole('button', { name: 'Next' }).click() }], ['conversation with extras', { screen: 'assistant', suggestions: true }, async (p) => { await p.keyboard.press('Control+f'); await p.keyboard.type('python') }],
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
]
await pool(!part('layout') ? [] : [...plain, ...looks], async ([w, h, s, user, set]) => {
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
      if (!/\bw1250\b|\bh760\b/.test(own) && W >= 1500 && H >= 850) for (const e of document.querySelectorAll('.app *')) if (!e.matches('.stream,.thread,.conv-list,textarea,.set-body,.set-body *,.xlist,.xtable,.xbars,.xdrives,.timeline ol') && !(e.matches('.sys,.dash-grid') && document.querySelector('.r4,.more-row')) && /auto|scroll/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1 && !document.documentElement.dataset.icons && !own.includes('h925')) out.push(`stray scrollbar: ${e.className || e.tagName} ${e.scrollHeight - e.clientHeight}px`)
      const panels = [...document.querySelectorAll('main .panel, main .timeline, main .composer, .side')].filter((e) => e.checkVisibility() && !e.closest('dialog'))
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
await b.close()
console.log(`${pass} passed, ${bad.length} failed`)
process.exitCode = bad.length ? 1 : 0
