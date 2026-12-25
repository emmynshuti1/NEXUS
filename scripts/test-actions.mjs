// Runs the actions of the assistant in the real application, asked for by a stand-in model on this computer.
// node scripts/test-actions.mjs <NEXUS.exe> [--safe]
// --safe leaves out what would disturb somebody who uses the computer: other windows, the browser, the look of Windows.
// Power actions are never run. Data goes into a folder of its own.
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { networkInterfaces, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { chromium } from 'playwright-core'

const exe = process.argv[2], safe = process.argv.includes('--safe'), only = (n) => process.argv.includes(`--${n}`), voiceOnly = only('voice'), part = (n) => !['switch', 'control', 'files'].some(only) || only(n)
const dir = mkdtempSync(join(tmpdir(), 'nexus-actions-')), files = join(dir, 'files')
mkdirSync(join(files, 'empty'), { recursive: true })
for (const [n, t] of [['a.txt', 'one\ntwo\nthree\n'], ['b.txt', 'one\n2\nthree\n'], ['copy1.txt', 'same '.repeat(600)], ['copy2.txt', 'same '.repeat(600)], ['table.csv', 'name;age\nAnn;30\nBob;41\n']]) writeFileSync(join(files, n), t)
writeFileSync(join(files, 'dot.png'), Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg==', 'base64'))
mkdirSync(join(files, 'messy')); for (const n of ['x.jpg', 'y.pdf', 'z.mp3']) writeFileSync(join(files, 'messy', n), n)
const f = (n) => join(files, n)

// ---------- the stand-in model: "DO name {json}" becomes a call, its result becomes the answer
const sse = (res, list) => { res.writeHead(200, { 'content-type': 'text/event-stream' }); for (const d of list) res.write(`data: ${JSON.stringify({ choices: [{ index: 0, ...d }] })}\n\n`); res.end('data: [DONE]\n\n') }
const wav = (sec) => { const n = Math.round(sec * 16000), b = Buffer.alloc(44 + n * 2); b.write('RIFF', 0); b.writeUInt32LE(36 + n * 2, 4); b.write('WAVEfmt ', 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(16000, 24); b.writeUInt32LE(32000, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write('data', 36); b.writeUInt32LE(n * 2, 40); return b }
const seen = { tools: [], speech: [], asked: [] }
// Models that fail in every way a real one does, and one that works. A name says what happens.
const MODELS = { a: ['a-busy-flash', 'a-limited-flash', 'a-cut-flash', 'a-gone-flash'], b: ['b-good-flash', 'b-huge-pro'], key: ['key-flash'], broken: ['broken'], c: ['c-silent-flash'] }
const fail = (res, code, message) => { res.writeHead(code, { 'content-type': 'application/json' }); res.end(JSON.stringify({ error: { message } })) }
let down = false
const server = createServer((req, res) => {
  let body = Buffer.alloc(0); req.on('data', (c) => { body = Buffer.concat([body, c]) }); req.on('end', () => {
    const who = /^\/(a|b|c|key|broken)\//.exec(req.url)?.[1]
    if (who === 'key') return fail(res, 401, 'Invalid API key')
    if (who && req.url.split('?')[0].endsWith('/models')) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ data: MODELS[who].map((id) => ({ id })) })) }
    if (req.url.split('?')[0].endsWith('/models')) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ data: [{ id: 'stand-in' }, { id: 'stand-in-tts' }, { id: 'stand-in-whisper' }] })) }
    if (req.url.endsWith('/audio/speech')) { const t = JSON.parse(body).input; seen.speech.push(t); return void setTimeout(() => { res.writeHead(200, { 'content-type': 'audio/wav' }); res.end(wav(Math.max(1.2, t.length / 16))) }, 1200) }
    if (req.url.endsWith('/audio/transcriptions')) { seen.heard = body.length; res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ text: 'Hello from the recording' })) }
    if (!body.length) { res.writeHead(404); return res.end() }
    const q = JSON.parse(body), last = q.messages.at(-1); seen.asked.push(q.model)
    if (who && down || q.model === 'a-busy-flash' || q.model === 'broken') return fail(res, 503, 'The model is overloaded.')
    if (q.model === 'c-silent-flash') { seen.hung = (seen.hung ?? 0) + 1; req.on('close', () => { seen.freed = (seen.freed ?? 0) + 1 }); res.on('close', () => { seen.freed = (seen.freed ?? 0) + 1 }); return }
    if (q.model === 'a-limited-flash') return fail(res, 429, 'Rate limit reached')
    if (q.model === 'a-gone-flash') return fail(res, 404, 'No such model')
    if (q.model === 'a-cut-flash') { res.writeHead(200, { 'content-type': 'text/event-stream' }); res.write(`data: ${JSON.stringify({ choices: [{ index: 0, delta: { content: 'HALF AN ANSWER' } }] })}\n\n`); return void setTimeout(() => res.destroy(), 300) }
    seen.tools = (q.tools ?? []).map((t) => t.function.name)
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
await new Promise((ok) => server.listen(0, '0.0.0.0', ok))
const base = `http://127.0.0.1:${server.address().port}/v1`
// The same server under the address of this computer in its network counts as an online service.
const lan = Object.values(networkInterfaces()).flat().find((n) => n.family === 'IPv4' && !n.internal && /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(n.address))?.address
const online = (n) => `http://${lan}:${server.address().port}/${n}/v1`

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
await call('settings_set', { patch: { firstRunDone: true, seenVersion: (await call('app_info')).version, splash: false, defaultProvider: id, defaultModel: 'stand-in', userName: 'Alex', weatherPlace: 'Lisbon', updateCheck: false, notifications: false } })
await page.reload(); await page.waitForSelector('.app main'); await page.waitForTimeout(800)
if (await page.locator('dialog[open]').count()) await page.keyboard.press('Escape')

let conv = null, pass = 0; const bad = [], ran = new Set()
async function act(name, args = {}, want = /./, { deny = false, viaUse = false, error = false, may = false, remember = false } = {}) {
  const text = viaUse ? `DO use_action ${JSON.stringify({ action: name, arguments: JSON.stringify(args) })}` : `DO ${name} ${JSON.stringify(args)}`
  let out = '', status = ''
  try {
    const r = await call('chat_send', { args: { conversationId: conv, text, attachments: [], provider: null, model: null, private: false } }); conv = r.conversationId
    for (let i = 0; i < 240; i++) {
      await page.waitForTimeout(120)
      const ask = page.locator('dialog[open] .dialog-foot .btn').last(); if (await page.locator('dialog[open] .approval').count()) await (deny ? page.locator('dialog[open] .dialog-foot .btn').first() : remember ? page.locator('dialog[open] .dialog-foot .btn').nth(1) : ask).click().catch(() => {})
      const l = await call('messages_list', { conversation: conv, before: null, limit: 1 }), m = l.at(-1)
      if (m.role === 'assistant' && m.status !== 'streaming') { out = m.content; status = m.tools[0]?.status ?? m.status; break }
    }
  } catch (e) { out = String(e?.message ?? JSON.stringify(e)) }
  ran.add(name)
  const good = may || (deny ? status === 'denied' : error ? status === 'error' : status === 'ok') && want.test(out)
  if (good) pass++; else { bad.push(name); console.log(`FAIL ${name} [${status}] ${out.slice(0, 300)}`) }
  return out.replace(/^RESULT /, '')
}
/** A picture of the whole screen of a test machine, when a folder for it is named. Never of a person's computer. */
const shot = (name) => { if (process.env.PICTURES && process.env.CI) try { execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $i.Save('${join(process.cwd(), process.env.PICTURES, `${name}.png`)}')`]) } catch { /* only for looking at */ } }
const num = (s) => +(/\d+/.exec(s)?.[0] ?? 0)

// ---------- another model steps in
const reply = async (text, conversation = null) => {
  const r = await call('chat_send', { args: { conversationId: conversation, text, attachments: [], provider: null, model: null, private: false } })
  for (let i = 0; i < 3000; i++) { await page.waitForTimeout(150); const m = (await call('messages_list', { conversation: r.conversationId, before: null, limit: 1 })).at(-1); if (m.role === 'assistant' && m.status !== 'streaming') return { ...m, conversation: r.conversationId } }
  throw new Error('no reply')
}
const check = (name, v, info) => { if (v) pass++; else { bad.push(name); console.log('FAIL', name, typeof info === 'string' ? info : JSON.stringify(info)?.slice(0, 700)) } }
if (part('switch') && !voiceOnly) {
  if (!lan) console.log('no private network address, switching between online models was not tested')
  else {
    const add = (n, name) => call('provider_save', { config: { id: '', kind: 'compatible', name, baseUrl: online(n) }, key: null })
    const a = await add('a', 'Service A'), b = await add('b', 'Service B'), k = await add('key', 'Service without key')
    await call('settings_set', { patch: { defaultProvider: a, defaultModel: 'a-busy-flash', autoSwitch: true } }); seen.asked.length = 0
    let m = await reply('Hello?'); const sw = m.tools.find((t) => t.name === 'switch_model')
    check('another online model answers', m.status === 'ok' && m.content === 'Hello.' && m.model === 'b-good-flash' && sw?.detail === 'a-busy-flash' && sw?.id === 'unavailable', m)
    check('no dearer model was asked, and the half answer is gone', !seen.asked.includes('b-huge-pro') && !m.content.includes('HALF') && ['a-limited-flash', 'a-cut-flash', 'a-gone-flash'].every((x) => seen.asked.includes(x)) && seen.asked.at(-1) === 'b-good-flash', seen.asked)
    seen.asked.length = 0; const t0 = Date.now(); m = await reply('And again?', m.conversation); check('the next message goes straight to the model that works', m.model === 'b-good-flash' && seen.asked.join() === 'b-good-flash', [seen.asked, Date.now() - t0])
    const st = await call('ai_status', { provider: a, model: 'a-busy-flash' }); check('the state says who helps out', st.state === 'online' && st.standIn?.model === 'b-good-flash', st)
    await call('settings_set', { patch: { defaultModel: 'a-busy-flash' } }); seen.asked.length = 0; await reply('Choose it again', m.conversation); check('choosing the same model again asks it again', seen.asked[0] === 'a-busy-flash', seen.asked)
    const c = await add('c', 'Silent service'); await call('settings_set', { patch: { defaultProvider: c, defaultModel: 'c-silent-flash' } }); seen.asked.length = 0; const s0 = Date.now(); m = await reply('Anybody there?'); const took = Date.now() - s0
    check('nobody waits for a silent model: another one is asked beside it', m.status === 'ok' && m.content === 'Hello.' && seen.asked[0] === 'c-silent-flash' && took < 13_000, [took, seen.asked, m.model]); check('and the silent one is let go', seen.freed > 0, seen); console.log(`a silent model cost ${took} ms`); await call('provider_delete', { id: c, onlyKey: false }); await call('settings_set', { patch: { defaultProvider: a } })
    down = true; await call('settings_set', { patch: { defaultModel: 'a-limited-flash' } }); seen.asked.length = 0; m = await reply('Nobody online?')
    check('at last a model on this computer answers', m.status === 'ok' && m.content.length > 0 && !/^[ab]-/.test(m.model), m); console.log(`the local model that stepped in: ${m.model}, after ${m.latencyMs} ms`)
    down = false; const br = await call('provider_save', { config: { id: '', kind: 'compatible', name: 'Broken local', baseUrl: base.replace('/v1', '/broken/v1') }, key: null })
    await call('settings_set', { patch: { defaultProvider: br, defaultModel: 'broken' } }); seen.asked.length = 0; m = await reply('Only here please')
    check('a local model is replaced by a local one and never by an online one', m.status === 'ok' && m.tools[0]?.name === 'switch_model' && !seen.asked.some((x) => /^[ab]-/.test(x)), [m.model, seen.asked]); console.log(`in place of the local one: ${m.model}, after ${m.latencyMs} ms`)
    await call('settings_set', { patch: { autoSwitch: false } }); m = await reply('Nobody else'); check('switched off, the chosen model stands alone', m.status === 'error' && !m.tools.length, m)
    // an action done by the first model is not done again by the second
    await call('settings_set', { patch: { autoSwitch: true } })
    for (const x of [a, b, k, br]) await call('provider_delete', { id: x, onlyKey: false })
    await call('settings_set', { patch: { defaultProvider: id, defaultModel: 'stand-in' } })
  }
}
if (part('files') && !voiceOnly) { // Office files, PDF, pictures, archives
  writeFileSync(f('plan.md'), '# Plan\n\nSome **bold** words.\n\n- one\n- two\n\n| Item | Price |\n|---|---|\n| Tea | 2.50 |\n| Bread | 3 |\n\n# Second\n\nMore.')
  for (const to of ['docx', 'pdf', 'html', 'xlsx', 'csv']) await act('convert_document', { path: f('plan.md'), to }, /Created/)
  await act('read_file', { path: f('plan.docx') }, /Some bold words\.[\s\S]*Tea\s+2\.50/); await act('read_file', { path: f('plan.pdf') }, /Some bold words[\s\S]*Tea/); await act('read_file', { path: f('plan.html') }, /Some bold words/)
  await act('read_spreadsheet', { path: f('plan.xlsx') }, /Tea \| 2\.5/); await act('summarise_column', { path: f('plan.xlsx'), column: 'Price' }, /Sum: 5\.5/); await act('summarise_column', { path: f('table.csv'), column: 'age' }, /Average: 35\.5/); await act('convert_document', { path: f('plan.xlsx'), to: 'docx' }, /plan \(2\)\.docx/)
  await act('count_pdf_pages', { path: f('plan.pdf') }, /[12] pages/); await act('merge_pdfs', { paths: `${f('plan.pdf')}\n${f('plan.pdf')}` }, /[24] pages/); await act('keep_pdf_pages', { path: f('plan joined.pdf'), pages: '2' }, /1 pages/); await act('turn_pdf_pages', { path: f('plan.pdf'), degrees: 90 }, /turned/); await act('read_file', { path: f('plan joined pages.pdf') }, /./)
  await act('convert_picture', { path: f('dot.png'), to: 'jpg' }, /dot\.jpg/); await act('resize_picture', { path: f('dot.png'), width: 40 }, /resized/); await act('get_picture_info', { path: f('dot resized.png') }, /40 x 40/); await act('turn_picture', { path: f('dot.png'), degrees: 90 }, /turned/); await act('crop_picture', { path: f('dot resized.png'), x: 0, y: 0, width: 10, height: 20 }, /part/); await act('get_picture_info', { path: f('dot resized part.png') }, /10 x 20/); await act('pictures_to_pdf', { paths: f('dot resized.png') }, /Created/)
  await act('replace_in_file', { path: f('b.txt'), find: 'three', replace: '3' }, /Replaced 1/); await act('add_to_file', { path: f('b.txt'), text: 'four' }, /Added/); await act('read_file', { path: f('b.txt') }, /one\n2\n3\nfour/)
  mkdirSync(f('names')); for (const n of ['IMG_1.jpg', 'IMG_2.jpg']) writeFileSync(join(f('names'), n), n); await act('rename_files', { folder: f('names'), find: 'IMG', replace: 'Trip' }, /Renamed 2/); check('files were renamed', existsSync(join(f('names'), 'Trip_1.jpg')))
  await act('compress_files', { path: f('names') }, /names\.zip/); await act('list_archive', { path: f('names.zip') }, /Trip_2\.jpg/); await act('compress_files', { path: f('b.txt') }, /zip/); await act('read_from_archive', { path: f('b.zip'), file: 'b.txt' }, /four/)
  writeFileSync(f('voice.wav'), wav(2)); await call('settings_set', { patch: { sttEngine: id } }); await act('transcribe_recording', { path: f('voice.wav') }, /Hello from the recording/); check('the sound of the file was sent', seen.heard > 60_000, seen.heard); await call('settings_set', { patch: { sttEngine: 'auto' } }); await act('get_date_time', {}, /week/i); writeFileSync(f('b.txt'), 'one\n2\nthree\n')
}
if (part('control') && !safe && !voiceOnly) { // operating another program: a small window made for this test
  const csc = 'C:/Windows/Microsoft.NET/Framework64/v4.0.30319/csc.exe', prog = join(dir, 'NxTestWindow.exe'), state = join(dir, 'state.txt')
  execFileSync(csc, ['/nologo', '/target:winexe', `/out:${prog}`, '/r:System.Windows.Forms.dll', '/r:System.Drawing.dll', resolve('scripts/test-window.cs')], { stdio: 'inherit' })
  const w = spawn(prog, [state], { detached: true, stdio: 'ignore' }); await page.waitForTimeout(3500)
  const W = 'NxTestWindow', now = () => { for (;;) { try { const v = Object.fromEntries(readFileSync(state, 'utf8').split('\n').filter(Boolean).map((l) => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1).trim()])); if ('deleted' in v) return v } catch { /* it is being written */ } } }
  const inside = async (name, want) => { await page.waitForTimeout(250); const s = now(); check(name, Object.entries(want).every(([k, v]) => s[k] === v), s) }
  await act('read_window', { window: W }, /field “Name”[\s\S]*button “Count”/); await act('fill_field', { window: W, field: 'Name', text: 'Ann é 你好' }, /Filled in/); await inside('text arrives in every script', { name: 'Ann é 你好' })
  shot('filled'); await act('fill_form', { window: W, fields: 'Name: Bob\nCity: Kigali' }, /Name, City/); await inside('a form is filled in', { name: 'Bob', city: 'Kigali' })
  await act('set_checkbox', { window: W, control: 'Agree', on: true }, /is on/); await act('choose_option', { window: W, field: 'Colour', option: 'Green' }, /Green/); await inside('checkbox and list', { agree: 'True', colour: 'Green' })
  await act('click_control', { window: W, control: 'Count' }, /Pressed/); await act('click_control', { window: W, control: 'Count' }, /Pressed/); await inside('a button is pressed twice', { count: '2' })
  await act('open_menu', { window: W, path: 'File > Say hello' }, /Chose/); await act('wait_for_text', { window: W, text: 'Hello from the menu', seconds: 8 }, /is there/)
  await act('click_control', { window: W, control: 'City' }, /Pressed/); await act('use_program_command', { window: W, command: 'select_all' }); await act('get_selected_text', {}, /Kigali/); await act('type_text', { window: W, text: 'Huye' }, /Typed 4/); await act('press_keys', { window: W, keys: 'Tab' }); await act('click_control', { window: W, control: 'City' }); await act('use_program_command', { window: W, command: 'select_all' }); await act('insert_text', { window: W, text: 'Musanze and more' }, /Inserted/); await inside('typed and inserted', { city: 'Musanze and more' })
  check('a password field is refused', /password/.test(await act('fill_field', { window: W, field: 'Secret', text: 'x' }, /password/, { error: true })) && now().secret === '')
  await act('find_on_screen', { window: W, text: 'Count' }, /at \d+/); await act('point_at', { window: W, text: 'Count', note: 'Press here', seconds: 6 }); await act('draw_on_screen', { shape: 'arrow', x: 100, y: 160, to_x: 250, to_y: 260, text: 'Look', seconds: 6 }); await page.waitForTimeout(300); shot('point-at'); await act('clear_drawings'); await act('get_front_window', {}, /./); await act('describe_under_pointer', {}, /At \d+/); await act('scroll_window', { window: W, direction: 'down', steps: 2 }); await act('move_pointer', { x: 200, y: 200 }); await act('wait_seconds', { seconds: 1 }); await act('take_window_picture', { name: W }, /Created/)
  const ocr = await act('read_screen', {}, /./, { may: true }); if (/Count|Agree/.test(ocr)) { await act('click_text', { window: W, text: 'Count' }, /Pressed/); await inside('words on the screen are pressed', { count: '3' }) } else console.log('text recognition is not installed on this machine')
  // allowed for the conversation: small steps go on by themselves, deleting asks again
  let asked = 0; await page.exposeFunction('nxAsked', () => { asked++ }); await page.evaluate(() => { window.__watch = setInterval(() => { const d = document.querySelector('dialog[open] .approval'); if (d && d !== window.__last) { window.__last = d; window.nxAsked() } }, 40) })
  await act('click_control', { window: W, control: 'Count' }, /Pressed/, { remember: true }); asked = 0; await act('click_control', { window: W, control: 'Count' }, /Pressed/); check('after allowing all steps NEXUS goes on by itself', asked === 0, asked); await act('click_control', { window: W, control: 'Delete all' }, /Pressed/); check('deleting is asked about every time', asked === 1, asked); await inside('it was pressed after the yes', { deleted: 'True' })
  // the user takes over: key presses that do not come from NEXUS
  const human = (keys, after, gap) => spawn('powershell', ['-NoProfile', '-Command', `Add-Type -Namespace T -Name K -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, System.UIntPtr e);'; Start-Sleep -Milliseconds ${after}; ${keys.map((x) => `[T.K]::keybd_event(${x},0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [T.K]::keybd_event(${x},0,2,[UIntPtr]::Zero); Start-Sleep -Milliseconds ${gap}`).join('; ')}`], { stdio: 'ignore' })
  await act('click_control', { window: W, control: 'City' }); human([16, 16, 16, 16, 16, 16, 16, 16], 1000, 1300); check('typing stops when the user presses a key', /took over/.test(await act('type_text', { window: W, text: 'abcd '.repeat(1800) }, /./, { error: true })) && now().city.length < 9000); conv = null
  await page.waitForTimeout(9000); await act('click_control', { window: W, control: 'Count' }, /Pressed/); human([27, 27], 1500, 180); const t1 = Date.now(); const halted = await reply('DO wait_seconds {"seconds":50}', conv); check('Esc twice stops NEXUS', halted.status === 'cancelled' && Date.now() - t1 < 25_000, [halted.status, Date.now() - t1]); conv = null
  await act('talk_with_nexus', {}, /open/); await act('click_control', { window: W, control: 'Count' }, /Pressed/); await act('talk_with_nexus', {}, /open/); await page.waitForTimeout(4000); const small = page.context().pages().find((x) => x.url().includes('view=talk')); shot('talk'); check('the small window opens', !!small)
  const front = execFileSync('powershell', ['-NoProfile', '-Command', "Add-Type -Namespace T -Name W -MemberDefinition '[DllImport(\"user32.dll\")] public static extern System.IntPtr GetForegroundWindow(); [DllImport(\"user32.dll\")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint p);'; $p = 0; [void][T.W]::GetWindowThreadProcessId([T.W]::GetForegroundWindow(), [ref]$p); (Get-Process -Id $p).ProcessName"], { encoding: 'utf8' }).trim(); check('and leaves the keyboard in the other program', front === 'NxTestWindow', front); if (small) await small.evaluate(() => window.__TAURI_INTERNALS__.invoke('window_action', { action: 'hide' }))
  await act('press_keys', { window: W, keys: 'Win+R' }, /./, { error: true }); if (!only('control')) { await act('minimize_other_windows', { name: W }); await act('tile_windows') } await act('move_window', { name: W, x: 40, y: 40 }); await act('set_window_transparency', { name: W, percent: 30 }); await act('close_program_windows', { name: W }, /1 windows/)
  try { process.kill(w.pid) } catch { /* it has closed */ }
}
if (!voiceOnly && part('rest')) {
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
await act('get_file_info', { path: f('a.txt') }, /Size/); await act('measure_folder', { path: files }, /files/); await act('count_files', { path: files }, /txt: \d/); await act('find_duplicate_files', {}, /1 groups/); await act('find_files_by_type', { type: 'csv' }, /table/); await act('find_old_files', { months: 1 }, /No such/); await act('find_empty_folders', {}, /empty/); await act('search_in_file', { path: f('a.txt'), words: 'TWO' }, /2: two/); await act('read_table', { path: f('table.csv') }, /2 rows, 2 columns/); await act('compare_files', { first: f('a.txt'), second: f('b.txt') }, /\+ 2/); await act('hash_file', { path: f('a.txt') }, /[0-9a-f]{64}/)
await act('create_folder', { parent: files, name: 'new' }); await act('copy_file', { path: f('a.txt'), folder: f('new') }); await act('rename_file', { path: join(f('new'), 'a.txt'), name: 'renamed' }, /renamed\.txt/); await act('move_file', { path: join(f('new'), 'renamed.txt'), folder: files }); await act('back_up_file', { path: f('a.txt') }, /Copied/); await act('compress_files', { path: f('messy') }, /messy\.zip/); await act('extract_archive', { path: f('messy.zip') }, /Unpacked 3/); await act('organise_folder', { path: f('messy') }, /1 to Pictures/); await act('delete_file', { path: f('renamed.txt') }, /Recycle Bin/)
if (!existsSync(join(files, 'messy', 'Documents', 'y.pdf')) || existsSync(f('renamed.txt')) || readFileSync(f('a.txt'), 'utf8') !== 'one\ntwo\nthree\n') { bad.push('files on disk'); console.log('FAIL the files are not where they should be') }
// NEXUS itself
for (const [n, a, w] of [['get_nexus_info', {}, /Actions: 3\d\d/], ['list_ai_models', {}, /Stand-in/], ['list_workflows', {}, /./], ['set_nexus_size', { text: 120, icons: 110 }, /text 120%/], ['set_nexus_size', { text: 100, icons: 100 }, /text 100%/], ['show_or_hide_card', { card: 'cpu', visible: false }, /./], ['show_or_hide_card', { card: 'cpu', visible: true }, /./], ['set_answer_style', { style: 'concise' }, /./], ['set_nexus_language', { language: 'fr' }, /./], ['set_nexus_language', { language: 'en' }, /./], ['set_accessibility', { option: 'high_contrast', on: true }, /./], ['set_accessibility', { option: 'high_contrast', on: false }, /./], ['set_nexus_notifications', { sounds: false }, /./], ['set_model_switching', { on: false }, /Only/], ['set_model_switching', { on: true }, /steps in/], ['set_sidebar', { width: 'narrow' }, /narrow/], ['set_sidebar', { width: 'wide' }, /wide/], ['choose_model', { name: 'stand-in' }, /stand-in/],  ['change_appearance', { theme: 'light' }, /./], ['change_appearance', { theme: 'dark' }, /./], ['set_reading_aloud', { on: false, speed_percent: 110 }, /110%/], ['stop_speaking', {}, /./], ['open_nexus_screen', { screen: 'system' }, /./], ['open_nexus_settings', { page: 'cards' }, /./]]) await act(n, a, w)
check('volume of single programs', /%|No program|No loudspeaker/.test(await act('list_program_volumes', {}, /./, { may: true })))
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
  for (const [n, a] of [['copy_to_clipboard', { text: ' a   b ' }], ['clean_clipboard', {}], ['add_to_clipboard', { text: 'c' }], ['read_clipboard', {}], ['save_clipboard_as_note', {}], ['create_password', {}], ['clear_clipboard', {}], ['write_document', { name: 'nexus-test', content: 'x' }], ['add_to_document', { name: 'nexus-test', text: 'y' }], ['take_screenshot', {}], ['create_qr_code', { text: 'https://example.com' }], ['set_windows_theme', { theme: 'dark' }], ['set_wallpaper', { path: f('dot.png') }], ['open_file', { path: f('a.txt') }], ['open_folder', { folder: 'documents' }], ['show_file_in_folder', { path: f('a.txt') }], ['open_windows_settings', { page: 'about' }], ['open_windows_tool', { tool: 'character_map' }], ['show_desktop', {}], ['minimize_all_windows', {}], ['open_task_view', {}], ['open_start_menu', {}], ['open_start_menu', {}], ['open_emoji_picker', {}], ['project_screen', {}], ['align_taskbar', { side: 'left' }], ['show_file_endings', { on: true }], ['show_hidden_files', { on: false }], ['set_pointer_speed', { speed: 10 }], ['swap_mouse_buttons', { on: false }], ['create_desktop_link', { name: 'NEXUS test', url: 'https://example.com' }], ['create_word_document', { name: 'nx', content: '# A\n\nb' }], ['create_spreadsheet', { name: 'nx', content: 'a;b\n1;2' }], ['create_presentation', { name: 'nx', content: '# A\n\n- b' }], ['create_pdf', { name: 'nx', content: '# A\n\nb' }], ['create_text_file', { name: 'nx.json', content: '{}' }], ['create_contact', { name: 'Ann Test', phone: '+250788123456' }], ['add_calendar_event', { title: 'Lunch', start: '2030-01-01T12:00' }], ['search_site', { site: 'github', query: 'nexus' }], ['open_web_app', { app: 'youtube' }], ['write_whatsapp', { text: 'Hi' }], ['open_quick_settings', {}], ['open_notification_center', {}], ['open_clipboard_history', {}], ['start_screen_snip', {}], ['new_virtual_desktop', {}], ['switch_virtual_desktop', { direction: 'previous' }], ['switch_virtual_desktop', { direction: 'next' }], ['close_virtual_desktop', {}], ['control_media', { action: 'play_pause' }], ['show_notification', { text: 'Test' }], ['speak_aloud', { text: 'Hello' }], ['set_power_plan', { plan: 'balanced' }],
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
