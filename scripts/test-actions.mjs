// Runs the actions of the assistant in the real application, asked for by a stand-in model on this computer.
// node scripts/test-actions.mjs <NEXUS.exe> [--safe]
// --safe leaves out what would disturb somebody who uses the computer: other windows, the browser, the look of Windows.
// Power actions are never run. Data goes into a folder of its own.
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { chromium } from 'playwright-core'

const exe = process.argv[2], safe = process.argv.includes('--safe'), voiceOnly = process.argv.includes('--voice')
const dir = mkdtempSync(join(tmpdir(), 'nexus-actions-')), files = join(dir, 'files')
mkdirSync(join(files, 'empty'), { recursive: true })
for (const [n, t] of [['a.txt', 'one\ntwo\nthree\n'], ['b.txt', 'one\n2\nthree\n'], ['copy1.txt', 'same '.repeat(600)], ['copy2.txt', 'same '.repeat(600)], ['table.csv', 'name;age\nAnn;30\nBob;41\n']]) writeFileSync(join(files, n), t)
writeFileSync(join(files, 'dot.png'), Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg==', 'base64'))
mkdirSync(join(files, 'messy')); for (const n of ['x.jpg', 'y.pdf', 'z.mp3']) writeFileSync(join(files, 'messy', n), n)
const f = (n) => join(files, n)

// ---------- the stand-in model: "DO name {json}" becomes a call, its result becomes the answer
const sse = (res, list) => { res.writeHead(200, { 'content-type': 'text/event-stream' }); for (const d of list) res.write(`data: ${JSON.stringify({ choices: [{ index: 0, ...d }] })}\n\n`); res.end('data: [DONE]\n\n') }
const wav = (sec) => { const n = Math.round(sec * 16000), b = Buffer.alloc(44 + n * 2); b.write('RIFF', 0); b.writeUInt32LE(36 + n * 2, 4); b.write('WAVEfmt ', 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(16000, 24); b.writeUInt32LE(32000, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write('data', 36); b.writeUInt32LE(n * 2, 40); return b }
const seen = { tools: [], speech: [] }
const server = createServer((req, res) => {
  let body = Buffer.alloc(0); req.on('data', (c) => { body = Buffer.concat([body, c]) }); req.on('end', () => {
    if (req.url.split('?')[0].endsWith('/models')) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ data: [{ id: 'stand-in' }, { id: 'stand-in-tts' }] })) }
    if (req.url.endsWith('/audio/speech')) { const t = JSON.parse(body).input; seen.speech.push(t); return void setTimeout(() => { res.writeHead(200, { 'content-type': 'audio/wav' }); res.end(wav(Math.max(1.2, t.length / 16))) }, 1200) }
    if (!body.length) { res.writeHead(404); return res.end() }
    const q = JSON.parse(body), last = q.messages.at(-1); seen.tools = (q.tools ?? []).map((t) => t.function.name)
    if (last.role === 'tool') return sse(res, [{ delta: { role: 'assistant', content: `RESULT ${last.content}` } }, { delta: {}, finish_reason: 'stop' }])
    const text = typeof last.content === 'string' ? last.content : last.content.map((c) => c.text ?? '').join(''), m = /DO (\w+) (\{[\s\S]*\})/.exec(text)
    if (m) return sse(res, [{ delta: { role: 'assistant', tool_calls: [{ index: 0, id: 'c1', type: 'function', function: { name: m[1], arguments: m[2] } }] } }, { delta: {}, finish_reason: 'tool_calls' }])
    if (text.includes('STORY')) { // written slowly, sentence by sentence
      res.writeHead(200, { 'content-type': 'text/event-stream' }); const w = 'The sun rises over the hills. A small bird sings near the old bridge, and the river answers. Then the town wakes up slowly.'.match(/\S+\s*/g); let i = 0
      const h = setInterval(() => { if (i < w.length) res.write(`data: ${JSON.stringify({ choices: [{ index: 0, delta: { content: w[i++] } }] })}\n\n`); else { clearInterval(h); res.end(`data: ${JSON.stringify({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }] })}\n\ndata: [DONE]\n\n`) } }, 60); return
    }
    sse(res, [{ delta: { role: 'assistant', content: 'Hello.' } }, { delta: {}, finish_reason: 'stop' }])
  })
})
await new Promise((ok) => server.listen(0, '127.0.0.1', ok))
const base = `http://127.0.0.1:${server.address().port}/v1`

// ---------- the application
const port = 9333, env = { ...process.env, NEXUS_DATA_DIR: join(dir, 'data'), NEXUS_TEST_PORT: String(port) }
let app
async function start() {
  app = spawn(exe, [], { env, stdio: 'ignore' }); let why = '', code = 'running'; app.once('exit', (c) => { code = `ended with ${c}` })
  for (let i = 0; ; i++) {
    try { const b = await chromium.connectOverCDP(`http://127.0.0.1:${port}`), p = b.contexts()[0].pages().find((x) => !x.url().includes('quick')); if (p) { await p.waitForFunction(() => document.querySelector('.app main') || document.querySelector('.guide'), null, { timeout: 60_000 }); return p } } catch (e) { why = String(e.message).slice(0, 300) }
    if (i > 160 || code !== 'running') { const log = join(dir, 'data', 'nexus.log'); throw new Error(`NEXUS did not start, ${code}. ${why}\n${existsSync(log) ? readFileSync(log, 'utf8') : 'no log'}\n${execFileSync('tasklist', { encoding: 'utf8' }).split('\n').filter((l) => /nexus|webview/i.test(l)).join('\n')}`) }
    await new Promise((r) => setTimeout(r, 750))
  }
}
const stop = async (p) => { await p.evaluate(() => window.__TAURI_INTERNALS__.invoke('window_action', { action: 'quit' })).catch(() => {}); await new Promise((r) => { app.once('exit', r); setTimeout(r, 8000) }) }
let page = await start()
await stop(page)
// A folder can only be allowed through a Windows dialog. The test writes it where the dialog would.
const py = existsSync('C:/hostedtoolcache/windows/Python') || process.platform === 'win32' ? 'python' : 'python3'
execFileSync(py, ['-c', 'import sqlite3,sys,re\nc=sqlite3.connect(sys.argv[1]);cols=[r[1] for r in c.execute("pragma table_info(kb_folders)")]\nprint(cols)\nc.execute("insert into kb_folders(path) values(?)" if "added_at" not in cols else "insert into kb_folders(path,added_at) values(?,0)",(sys.argv[2],));c.commit()', join(dir, 'data', 'nexus.db'), files], { stdio: 'inherit' })
page = await start()
const call = (c, a) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a])
const id = await call('provider_save', { config: { id: '', kind: 'compatible', name: 'Stand-in', baseUrl: base }, key: null })
await call('settings_set', { patch: { firstRunDone: true, seenVersion: 'x', splash: false, defaultProvider: id, defaultModel: 'stand-in', userName: 'Alex', weatherPlace: 'Lisbon', updateCheck: false, notifications: false } })
await page.reload(); await page.waitForSelector('.app main'); await page.waitForTimeout(800)
if (await page.locator('dialog[open]').count()) await page.keyboard.press('Escape')

let conv = null, pass = 0; const bad = [], ran = new Set()
async function act(name, args = {}, want = /./, { deny = false, viaUse = false } = {}) {
  const text = viaUse ? `DO use_action ${JSON.stringify({ action: name, arguments: JSON.stringify(args) })}` : `DO ${name} ${JSON.stringify(args)}`
  let out = '', status = ''
  try {
    const r = await call('chat_send', { args: { conversationId: conv, text, attachments: [], provider: null, model: null, private: false } }); conv = r.conversationId
    for (let i = 0; i < 240; i++) {
      await page.waitForTimeout(120)
      const ask = page.locator('dialog[open] .dialog-foot .btn').last(); if (await page.locator('dialog[open] .approval').count()) await (deny ? page.locator('dialog[open] .dialog-foot .btn').first() : ask).click().catch(() => {})
      const l = await call('messages_list', { conversation: conv, before: null, limit: 1 }), m = l.at(-1)
      if (m.role === 'assistant' && m.status !== 'streaming') { out = m.content; status = m.tools[0]?.status ?? m.status; break }
    }
  } catch (e) { out = String(e?.message ?? JSON.stringify(e)) }
  ran.add(name)
  const good = (deny ? status === 'denied' : status === 'ok') && want.test(out)
  if (good) pass++; else { bad.push(name); console.log(`FAIL ${name} [${status}] ${out.slice(0, 300)}`) }
  return out.replace(/^RESULT /, '')
}
const num = (s) => +(/\d+/.exec(s)?.[0] ?? 0)

if (!voiceOnly) {
// text, numbers, dates
await act('count_words', { text: 'one two' }, /Words: 2/); await act('change_case', { text: 'a b', style: 'title' }, /A B/); await act('sort_lines', { text: 'b\na' }, /a\nb/); await act('remove_duplicate_lines', { text: 'a\na' }, /1 repeated/); await act('replace_text', { text: 'cat', find: 'c', replace: 'b' }, /bat/)
await act('extract_emails', { text: 'x a@b.org' }, /a@b.org/); await act('extract_links', { text: 'x https://a.org' }, /a\.org/); await act('extract_numbers', { text: '1 and 2' }, /Sum: 3/); await act('clean_text', { text: ' a   b ' }, /a b/); await act('compare_texts', { first: 'a', second: 'b' }, /\+ b/)
await act('encode_text', { text: 'hi', format: 'base64' }, /aGk=/); await act('decode_text', { text: 'aGk=', format: 'base64' }, /hi/); await act('hash_text', { text: 'abc' }, /ba7816bf/); await act('format_json', { text: '{"a":1}' }, /"a": 1/)
await act('calculate_percentage', { kind: 'of', a: 10, b: 50 }, /is 5/); await act('split_bill', { total: 30, people: 3 }, /10/); await act('loan_payment', { amount: 1200, yearly_rate: 0, months: 12 }, /100/); await act('savings_growth', { start: 1, monthly: 1, yearly_rate: 0, years: 1 }, /13/); await act('summarize_numbers', { numbers: '1 2 3' }, /Mean: 2/); await act('convert_number_base', { value: '10', from: 10, to: 2 }, /1010/)
await act('random_number', { from: 1, to: 6 }, /[1-6]/); await act('pick_random', { options: 'a,b' }, /[ab]/); await act('convert_colour', { colour: '#fff' }, /255/); await act('calculate', { expression: '2+3*4' }, /14/); await act('convert_units', { value: 1, from: 'km', to: 'm' }, /1000/)
await act('world_time', { place: 'Tokyo' }, /Asia\/Tokyo/); await act('convert_time', { time: '2026-01-10T12:00', from: 'Lisbon', to: 'Tokyo' }, /21:00/); await act('add_to_date', { from: '2026-01-31', months: 1 }, /28 February/); await act('week_number', {}, /week/); await act('calculate_age', { birth_date: '2000-01-01' }, /years old/); await act('show_month', { month: '2026-12' }, /December/); await act('moon_phase', {}, /lit/); await act('date_difference', { to: '2030-01-01' }, /days/)
// this computer
for (const [n, a, w] of [['get_system_status', {}, /CPU/], ['get_hardware_info', {}, /Processor/], ['get_network_info', {}, /Computer name/], ['list_disks', {}, /GB/], ['run_system_check', {}, /Health score/], ['list_processes', {}, /CPU/], ['get_battery_details', {}, /batter|Charge/i], ['get_screen_info', {}, /Screen 1/], ['get_power_plan', {}, /power plan is/], ['keep_awake', { on: true }, /awake/], ['keep_awake', { on: false }, /may sleep/], ['list_startup_programs', {}, /./], ['get_top_programs', { by: 'cpu' }, /processor/], ['get_usage_history', { hours: 2 }, /./], ['get_recycle_bin', {}, /./], ['list_applications', { filter: 'e' }, /./], ['list_windows', {}, /./]]) await act(n, a, w)
// notes, tasks, reminders, prompts, memory
await act('create_note', { title: 'Shopping', body: 'milk' }); const note = num(await act('list_notes', { query: 'Shopping' }, /Shopping/)); await act('read_note', { id: note }, /milk/); await act('add_to_note', { id: note, text: 'bread' }); await act('edit_note', { id: note, title: 'List' }); await act('read_note', { id: note }, /List\n\nmilk\nbread/)
await act('create_tasks', { lines: '- one\n- two' }, /2 tasks/); const task = num(await act('create_task', { title: 'Write' }, /Task \d+/)); await act('list_tasks', {}, /Write/); await act('rename_task', { id: task, title: 'Write more' }, /Write more/); await act('schedule_task', { id: task, due: '2020-01-01T09:00' }, /2020/); await act('list_due_tasks', {}, /late/); await act('start_task', { id: task }, /Started/); await act('complete_task', { id: task }, /Completed/); await act('reopen_task', { id: task }, /Reopened/); await act('search_tasks', { words: 'more' }, /Write more/); await act('summarise_tasks', {}, /Open: 3/); await act('complete_task', { id: task }); await act('clear_finished_tasks', {}, /1 finished/); const t2 = num(await act('search_tasks', { words: 'two' }, /two/)); await act('delete_task', { id: t2 }, /Deleted/)
await act('create_reminder', { text: 'Call', when: '2030-01-01T10:00' }); const rem = num(await act('list_reminders', {}, /Call/)); await act('snooze_reminder', { id: rem, minutes: 60 }, /rings again/); await act('delete_reminder', { id: rem }); await act('start_timer', { minutes: 30 }, /30 minutes/); await act('start_focus_session', { minutes: 25 }); await act('stop_focus_session', {}, /ended/); await act('get_briefing', {}, /./); await act('open_calendar'); await page.keyboard.press('Escape')
await act('save_prompt', { title: 'Mail', prompt: 'Write a mail' }); await act('list_saved_prompts', {}, /Mail/); await act('remember_fact', { fact: 'Likes tea' }); await act('list_remembered_facts', {}, /tea/); await act('forget_fact', { words: 'tea' }, /Forgotten/); await act('list_saved_messages', {}, /./); await act('get_usage_insights', {}, /Messages/); await act('delete_note', { id: note }, /Deleted/)
// conversations
const other = (await call('chat_send', { args: { conversationId: null, text: 'Hello there', attachments: [], provider: null, model: null, private: false } })).conversationId; await page.waitForTimeout(900)
await act('list_conversations', {}, /Hello there/); await act('search_conversations', { query: 'Hello' }, /Hello/); await act('rename_conversation', { id: other, title: 'Greeting' }, /Greeting/); await act('pin_conversation', { id: other, pinned: true }); await act('move_conversation', { id: other, folder: 'Old' }); await act('save_conversation_as_note', { id: other }, /note/); await act('delete_conversation', { id: other }, /Deleted/)
// files
await act('list_folder', { path: files }, /a\.txt/); await act('find_files', { query: 'table' }, /table\.csv/); await act('search_documents', { query: 'three' }, /./); await act('read_file', { path: f('a.txt') }, /two/); await act('find_recent_files', {}, /a\.txt/); await act('find_large_files', {}, /./)
await act('get_file_info', { path: f('a.txt') }, /Size/); await act('measure_folder', { path: files }, /files/); await act('count_files', { path: files }, /txt: 4/); await act('find_duplicate_files', {}, /1 groups/); await act('find_files_by_type', { type: 'csv' }, /table/); await act('find_old_files', { months: 1 }, /No such/); await act('find_empty_folders', {}, /empty/); await act('search_in_file', { path: f('a.txt'), words: 'TWO' }, /2: two/); await act('read_table', { path: f('table.csv') }, /2 rows, 2 columns/); await act('compare_files', { first: f('a.txt'), second: f('b.txt') }, /\+ 2/); await act('hash_file', { path: f('a.txt') }, /[0-9a-f]{64}/)
await act('create_folder', { parent: files, name: 'new' }); await act('copy_file', { path: f('a.txt'), folder: f('new') }); await act('rename_file', { path: join(f('new'), 'a.txt'), name: 'renamed' }, /renamed\.txt/); await act('move_file', { path: join(f('new'), 'renamed.txt'), folder: files }); await act('back_up_file', { path: f('a.txt') }, /Copied/); await act('compress_files', { path: f('messy') }, /messy\.zip/); await act('extract_archive', { path: f('messy.zip') }, /Unpacked 3/); await act('organise_folder', { path: f('messy') }, /1 to Pictures/); await act('delete_file', { path: f('renamed.txt') }, /Recycle Bin/)
if (!existsSync(join(files, 'messy', 'Documents', 'y.pdf')) || existsSync(f('renamed.txt')) || readFileSync(f('a.txt'), 'utf8') !== 'one\ntwo\nthree\n') { bad.push('files on disk'); console.log('FAIL the files are not where they should be') }
// NEXUS itself
for (const [n, a, w] of [['get_nexus_info', {}, /Actions: 2\d\d/], ['list_ai_models', {}, /Stand-in/], ['list_workflows', {}, /./], ['set_nexus_size', { text: 120, icons: 110 }, /text 120%/], ['set_nexus_size', { text: 100, icons: 100 }, /text 100%/], ['show_or_hide_card', { card: 'cpu', visible: false }, /./], ['show_or_hide_card', { card: 'cpu', visible: true }, /./], ['set_answer_style', { style: 'concise' }, /./], ['set_nexus_language', { language: 'fr' }, /./], ['set_nexus_language', { language: 'en' }, /./], ['set_accessibility', { option: 'high_contrast', on: true }, /./], ['set_accessibility', { option: 'high_contrast', on: false }, /./], ['set_nexus_notifications', { sounds: false }, /./], ['change_appearance', { theme: 'light' }, /./], ['change_appearance', { theme: 'dark' }, /./], ['set_reading_aloud', { on: false, speed_percent: 110 }, /110%/], ['stop_speaking', {}, /./], ['open_nexus_screen', { screen: 'system' }, /./], ['open_nexus_settings', { page: 'cards' }, /./]]) await act(n, a, w)
if (!(await page.locator('#st-cards[aria-selected=true]').count())) { bad.push('settings page'); console.log('FAIL the settings page did not open') }
await act('open_nexus_view', { view: 'insights' }); await page.waitForTimeout(200); if (!(await page.locator('dialog[open]').count())) { bad.push('view'); console.log('FAIL the view did not open') } await page.keyboard.press('Escape')
// internet, each service once
for (const [n, a, w] of [['get_weather', {}, /Lisbon/], ['get_sun_times', {}, /sunrise/], ['get_air_quality', {}, /air quality/], ['convert_currency', { amount: 10, from: 'USD', to: 'EUR' }, /EUR/], ['get_holidays', { country: 'FR' }, /202\d/], ['define_word', { word: 'house' }, /noun/], ['read_wikipedia', { topic: 'Lisbon' }, /Portugal/], ['check_website', { url: 'example.com' }, /200/], ['read_web_page', { url: 'https://example.com' }, /Example/], ['read_news_feed', { url: 'https://github.com/emmynshuti1/NEXUS/releases.atom' }, /NEXUS/], ['test_internet', {}, /Google/], ['set_weather_town', { town: 'Porto' }, /Porto/], ['check_for_updates', {}, /ersion/]]) await act(n, a, w)
// permission and the way an online model reaches everything else
await act('open_url', { url: 'https://example.com' }, /./, { deny: true }); await act('delete_file', { path: f('a.txt') }, /./, { deny: true }); if (!existsSync(f('a.txt'))) { bad.push('denied'); console.log('FAIL a denied deletion was carried out') }
await act('calculate', { expression: '6*7' }, /42/, { viaUse: true })
if (seen.tools.length > 16) { bad.push('offered'); console.log('FAIL a local model was told about', seen.tools.length, 'actions') }

if (!safe) { // what a person at the computer would notice
  const w = spawn('mspaint.exe', [], { detached: true }); await page.waitForTimeout(5000)
  const P = { name: 'mspaint' }
  await act('open_application', { name: 'Notepad' }, /Opened/); await page.waitForTimeout(2500)
  for (const [n, a] of [['maximize_window', P], ['restore_window', P], ['snap_window', { ...P, side: 'left' }], ['resize_window', { ...P, width: 700, height: 500 }], ['keep_window_on_top', { ...P, on: true }], ['keep_window_on_top', { ...P, on: false }], ['minimize_window', P], ['switch_window', P], ['arrange_side_by_side', { left: 'mspaint', right: 'notepad' }], ['close_window', { name: 'notepad' }], ['end_program', P]]) await act(n, a)
  for (const [n, a] of [['copy_to_clipboard', { text: ' a   b ' }], ['clean_clipboard', {}], ['add_to_clipboard', { text: 'c' }], ['read_clipboard', {}], ['save_clipboard_as_note', {}], ['create_password', {}], ['clear_clipboard', {}], ['write_document', { name: 'nexus-test', content: 'x' }], ['add_to_document', { name: 'nexus-test', text: 'y' }], ['take_screenshot', {}], ['create_qr_code', { text: 'https://example.com' }], ['set_windows_theme', { theme: 'dark' }], ['set_wallpaper', { path: f('dot.png') }], ['open_file', { path: f('a.txt') }], ['open_folder', { folder: 'documents' }], ['show_file_in_folder', { path: f('a.txt') }], ['open_windows_settings', { page: 'about' }], ['open_windows_tool', { tool: 'character_map' }], ['show_desktop', {}], ['minimize_all_windows', {}], ['open_task_view', {}], ['open_quick_settings', {}], ['open_notification_center', {}], ['open_clipboard_history', {}], ['start_screen_snip', {}], ['new_virtual_desktop', {}], ['switch_virtual_desktop', { direction: 'previous' }], ['control_media', { action: 'play_pause' }], ['show_notification', { text: 'Test' }], ['speak_aloud', { text: 'Hello' }], ['set_power_plan', { plan: 'balanced' }],
    ['open_url', { url: 'https://example.com' }], ['search_web', { query: 'nexus' }], ['open_map', { place: 'Lisbon' }], ['search_images', { query: 'x y' }], ['search_videos', { query: 'x' }], ['search_news', { query: 'x' }], ['search_music', { query: 'x/y' }], ['translate_online', { text: 'hi', to: 'fr' }], ['get_directions', { to: 'Porto', from: 'Lisbon' }]]) await act(n, a)
  w.unref()
}

}
// the voice leads, the text follows, with real sound in the real program
await call('settings_set', { patch: { speakReplies: true, ttsEngine: id, ttsRate: 1 } }); await page.waitForTimeout(300)
await page.keyboard.press('Control+2'); await page.waitForTimeout(300); await page.fill('#composer', 'STORY'); await page.keyboard.press('Enter')
const notes = () => page.locator('.toast').allInnerTexts(); const track = []; const t0 = Date.now(); while (Date.now() - t0 < 25_000) { const s = await page.evaluate(() => { const m = document.querySelector('.row:last-child .msg.bot'); return { text: m?.querySelector('.msg-body')?.innerText ?? '', state: m?.querySelector('.state')?.innerText ?? '' } }); track.push({ at: Date.now() - t0, ...s }); if (s.state.includes('GENERATED') && s.text.includes('slowly.')) break; await page.waitForTimeout(100) }
const lens = track.filter((x) => x.text.startsWith('The sun')).map((x) => x.text.length), spoke = track.some((x) => x.state.includes('SPEAKING'))
const quiet = track.filter((x) => x.at < 1000).every((x) => !x.text.startsWith('The sun')), steps = new Set(lens).size
if (spoke && quiet && steps > 8 && lens.every((v, i) => !i || v >= lens[i - 1])) pass++; else { bad.push('voice'); console.log('FAIL the text does not follow the voice', { spoke, quiet, steps, last: track.at(-1) }) }
if (!seen.speech.length) { bad.push('online voice'); console.log('FAIL the chosen voice was not used', await notes(), JSON.stringify(await call('speech_options'))) }
console.log(`voice: first words after ${track.find((x) => x.text.startsWith('The sun'))?.at} ms, written in ${steps} steps, ${seen.speech.length} spoken parts, finished after ${track.at(-1).at} ms`)

await stop(page)
console.log(`${pass} passed, ${bad.length} failed, ${ran.size} different actions run`)
server.close()
try { rmSync(dir, { recursive: true, force: true }) } catch { /* a file may still be open */ }
process.exit(bad.length ? 1 : 0)
