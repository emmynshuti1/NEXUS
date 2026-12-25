// Tests the small talk window in the real application with the real mouse of Windows: moving, resizing, shrinking,
// answering, speaking and closing. A page alone cannot show whether a window can be moved or closed.
// node scripts/test-window.mjs <NEXUS.exe> [--no-mouse]
// The mouse is touched only when nobody has used the computer for 15 seconds. The real microphone is never opened: a recorded
// voice, noise and tones take its place, and go the same way through the page, the core and its detector of speech.
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { chromium } from 'playwright-core'

const exe = process.argv[2], dir = mkdtempSync(join(tmpdir(), 'nexus-window-')), out = 'tests/visual/out'
mkdirSync(out, { recursive: true })
const sleep = (n) => new Promise((r) => setTimeout(r, n))
const ps = (...a) => execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/mouse.ps1', ...a.map(String)], { encoding: 'utf8' }).trim()

// ---------- a model on this computer that says what the test needs
const ANSWERS = { FRENCH: 'Bonjour ! Je peux tout à fait parler français avec vous. Comment puis-je vous aider ?', LONG: 'This is the first sentence. '.repeat(24).trim() }
const seen = { heard: 0, said: [] }
const beep = (secs) => { const n = Math.round(16000 * secs), b = Buffer.alloc(44 + n * 2); b.write('RIFF', 0); b.writeUInt32LE(36 + n * 2, 4); b.write('WAVEfmt ', 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(16000, 24); b.writeUInt32LE(32000, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write('data', 36); b.writeUInt32LE(n * 2, 40); return b }
const server = createServer((req, res) => {
  let body = Buffer.alloc(0); req.on('data', (c) => { body = Buffer.concat([body, c]) }); req.on('end', () => {
    const json = (o) => { res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify(o)) }
    if (req.url.split('?')[0].endsWith('/models')) return json({ data: [{ id: 'stand-in' }, { id: 'stand-in-whisper' }, { id: 'stand-in-tts' }] })
    if (req.url.endsWith('/audio/transcriptions')) { seen.heard++; return json({ text: 'Parle FRENCH avec moi' }) }
    if (!body.length) { res.writeHead(404); return res.end() }
    if (req.url.endsWith('/audio/speech')) { const { input } = JSON.parse(body); seen.said.push(input); setTimeout(() => { res.writeHead(200, { 'content-type': 'audio/wav' }); res.end(beep(1.2)) }, 60); return }
    const q = JSON.parse(body), last = q.messages.at(-1), text = typeof last.content === 'string' ? last.content : last.content.map((c) => c.text ?? '').join('')
    const send = (list) => { res.writeHead(200, { 'content-type': 'text/event-stream' }); for (const d of list) res.write(`data: ${JSON.stringify({ choices: [{ index: 0, ...d }] })}\n\n`); res.end('data: [DONE]\n\n') }
    if (last.role === 'tool') return send([{ delta: { role: 'assistant', content: `RESULT ${last.content}` } }, { delta: {}, finish_reason: 'stop' }])
    const m = /DO (\w+) (\{[\s\S]*\})/.exec(text)
    if (m) return send([{ delta: { role: 'assistant', tool_calls: [{ index: 0, id: 'c1', type: 'function', function: { name: m[1], arguments: m[2] } }] } }, { delta: {}, finish_reason: 'tool_calls' }])
    const say = Object.entries(ANSWERS).find(([k]) => text.includes(k))?.[1] ?? 'Hello there. I can hear you.'
    send([...say.match(/\S+\s*/g).map((content) => ({ delta: { content } })), { delta: {}, finish_reason: 'stop' }])
  })
})
await new Promise((ok) => server.listen(0, '127.0.0.1', ok))

// ---------- files for the preview: a real PDF of two pages, a table, a picture, a sound and a Word document
const docs = join(dir, 'files'); mkdirSync(docs)
const F = (n) => join(docs, n), edge = ['C:/Program Files (x86)', 'C:/Program Files'].map((d) => `${d}/Microsoft/Edge/Application/msedge.exe`).find(existsSync)
writeFileSync(F('page.html'), '<body style="font:28px Arial"><h1>Quarterly report</h1><p>Revenue was $12,400 on 14 March 2026.</p><div style="break-before:page"></div><h1>Second page</h1><p>Kigali grows fast.</p>')
if (edge) { spawnSync(edge, ['--headless=new', '--disable-gpu', `--user-data-dir=${join(dir, 'print')}`, '--no-pdf-header-footer', `--print-to-pdf=${F('report.pdf')}`, `file:///${F('page.html').replace(/\\/g, '/')}`], { timeout: 60_000 }) }
writeFileSync(F('sales.csv'), 'City;Sales\n' + Array.from({ length: 3000 }, (_, i) => `${['Kigali', 'Huye'][i % 2]};${(i * 37) % 1000}`).join('\n'))
writeFileSync(F('dot.png'), Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP8z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg==', 'base64'))
{ const n = 16000, b = Buffer.alloc(44 + n * 2); b.write('RIFF', 0); b.writeUInt32LE(36 + n * 2, 4); b.write('WAVEfmt ', 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(16000, 24); b.writeUInt32LE(32000, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write('data', 36); b.writeUInt32LE(n * 2, 40); writeFileSync(F('tone.wav'), b) }
execFileSync('python', ['-c', `import zipfile,sys
z=zipfile.ZipFile(sys.argv[1],'w')
z.writestr('word/document.xml','<w:document xmlns:w="x"><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Our plan</w:t></w:r></w:p><w:p><w:r><w:t>We </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>must</w:t></w:r><w:r><w:t> go.</w:t></w:r></w:p></w:body></w:document>')
z.close()`, F('plan.docx')])

// A free port each time, because the browser part of a copy that was stopped may keep its port for a while.
const debug = await new Promise((ok) => { const x = createServer().listen(0, '127.0.0.1', () => { const { port } = x.address(); x.close(() => ok(port)) }) })
const env = { ...process.env, NEXUS_DATA_DIR: dir, NEXUS_TEST_PORT: String(debug), NEXUS_TEST_SILENT: '1' }
const invoke = (p, c, a) => p.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a])
let app, browser, page
async function start() {
  app = spawn(exe, [], { env, stdio: 'ignore' }); page = null
  for (let i = 0; i < 80 && !page; i++) { await sleep(700); try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${debug}`); page = browser.contexts()[0].pages()[0] } catch { /* not yet */ } }
  if (!page) throw new Error('NEXUS did not start')
  await page.waitForFunction(() => document.querySelector('.app main') || document.querySelector('.guide'), null, { timeout: 60_000 })
}
await start(); await invoke(page, 'window_action', { action: 'quit' }).catch(() => {}); await sleep(3000)
// Files are normally chosen in a dialog of Windows. Here they are written where the dialog would put them.
const names = ['report.pdf', 'sales.csv', 'dot.png', 'tone.wav', 'plan.docx'].filter((n) => existsSync(F(n)))
execFileSync('python', ['-c', `import sqlite3,sys,json,base64
c=sqlite3.connect(sys.argv[1]);c.execute("insert into conversations(id,title,created_at,updated_at) values(900,'Files',1,9999999999999)")
a=[{"name":n,"kind":"document","size":100,"text":"[Page 1]\\nQuarterly report. Revenue was $12,400 on 14 March 2026.\\n\\n[Page 2]\\nSecond page. Kigali grows fast.","image":None,"path":sys.argv[2]+"\\\\"+n,"truncated":False} for n in json.loads(sys.argv[3])]
for x in a:
  if x["name"]=="dot.png": x["image"]={"mime":"image/png","data":base64.b64encode(open(x["path"],"rb").read()).decode()};x["text"]=None
c.execute("insert into messages(conversation_id,role,content,attachments,created_at) values(900,'user','Look at these',?,2)",(json.dumps(a),))
c.execute("insert into messages(conversation_id,role,content,created_at) values(900,'assistant','Kigali grows fast [report.pdf, p. 2].',3)");c.commit()`, join(dir, 'nexus.db'), docs, JSON.stringify(names)])
await start()
let pass = 0; const bad = []
const check = (name, ok, extra = '') => { if (ok) pass++; else bad.push(name); console.log(`${ok ? '  ok ' : 'FAIL '} ${name}${ok && extra === '' ? '' : `  ${typeof extra === 'string' ? extra : JSON.stringify(extra)}`}`) }

const id = await invoke(page, 'provider_save', { config: { id: '', kind: 'compatible', name: 'Stand-in', baseUrl: `http://127.0.0.1:${server.address().port}/v1` }, key: null })
await invoke(page, 'settings_set', { patch: { firstRunDone: true, seenVersion: (await invoke(page, 'app_info')).version, splash: false, defaultProvider: id, defaultModel: 'stand-in', updateCheck: false, notifications: false, sttEngine: 'local', speakReplies: false, toolPermissions: {} } })
await page.reload(); await page.waitForSelector('.app main'); await sleep(800)

// ---------- helpers for the small window
const win = () => ps('windows', app.pid).split(/\r?\n/).filter(Boolean).map((l) => { const [L, T, R, B, cls, ...t] = l.split(' '); return { x: +L, y: +T, w: R - L, h: B - T, cls, title: t.join(' ') } }).filter((w) => w.title === 'NEXUS' && w.w < 700 && w.h < 700)[0] ?? null
let conv = null
const open = async () => { const r = await invoke(page, 'chat_send', { args: { conversationId: conv, text: 'DO talk_with_nexus {}', attachments: [], provider: null, model: null, private: false } }); conv = r.conversationId; for (let i = 0; i < 40; i++) { await sleep(250); if (win()) return true } return false }
const talk = () => browser.contexts()[0].pages().find((p) => p.url().includes('view=talk'))
// What the microphone delivers: a voice of two seconds after half a second, or a keyboard, a fan and tones, or silence.
const voice = readFileSync('src-tauri/tests/voice.pcm').toString('base64')
const stage = (p) => p.evaluate((b64) => {
  const raw = atob(b64), pcm = new Int16Array(raw.length / 2); for (let i = 0; i < pcm.length; i++) pcm[i] = raw.charCodeAt(i * 2) | (raw.charCodeAt(i * 2 + 1) << 8)
  window.__tracks ??= []; window.__sound = 'voice'; window.__slow = 0
  navigator.mediaDevices.getUserMedia = async () => {
    await new Promise((r) => setTimeout(r, window.__slow))
    const c = new AudioContext(), d = c.createMediaStreamDestination(), n = c.createBuffer(1, 16000 * 30, 16000), x = n.getChannelData(0), kind = window.__sound
    if (kind === 'voice') for (let i = 0; i < pcm.length; i++) x[8000 + i] = pcm[i] / 32768
    if (kind === 'noise') for (let i = 0; i < x.length; i++) { const t = i / 16000, key = (t * 5.3) % 1 < 0.012 ? 0.5 : 0; x[i] = (Math.random() * 2 - 1) * (0.05 + key) + (t % 3 < 0.12 ? 0.15 * Math.sin(t * 2 * Math.PI * 880) : 0) + 0.03 * Math.sin(t * 2 * Math.PI * 100) }
    const s = c.createBufferSource(); s.buffer = n; s.connect(d); s.start(); window.__tracks.push(...d.stream.getTracks()); return d.stream
  }
}, voice)
const live = (p) => p.evaluate(() => (window.__tracks ?? []).filter((t) => t.readyState === 'live').length)
const until = async (f, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end;) { const v = await f(); if (v) return v; await sleep(120) } return f() }

// Another program is in front, as in real life. It is also the one that is written into later.
let mouse = !process.argv.includes('--no-mouse')
if (mouse && !process.env.CI) { mouse = !!(await until(() => +ps('idle') >= 15, 240_000)); if (!mouse) console.log('somebody is using this computer, so the mouse was left alone') }
let w = null; const state = join(dir, 'state.txt')
if (mouse && (process.env.CI || process.argv.includes('--keys'))) {
  const csc = 'C:/Windows/Microsoft.NET/Framework64/v4.0.30319/csc.exe', prog = join(dir, 'NxTestWindow.exe')
  execFileSync(csc, ['/nologo', '/target:winexe', `/out:${prog}`, '/r:System.Windows.Forms.dll', '/r:System.Drawing.dll', resolve('scripts/test-window.cs')], { stdio: 'inherit' })
  w = spawn(prog, [state], { stdio: 'ignore' }); await until(() => existsSync(state)); await sleep(1500)
  const t = ps('windows', w.pid).split(/\r?\n/).find((l) => l.endsWith('Window for tests')).split(' ').map(Number); ps('click', t[0] + 200, t[1] + 14); await sleep(400)
}
check('the small window opens', await open()); await sleep(w ? 300 : 1500)
const small = talk()
await small.waitForSelector('.talk-win'); await stage(small); await stage(page)
const f = await small.evaluate(() => devicePixelRatio), first = win()
check('it is small', first.w <= 345 * f && first.h <= 175 * f, [first.w / f, first.h / f])
await small.screenshot({ path: `${out}/talk-small.png` })
const at = async (sel) => { const r = await small.locator(sel).first().boundingBox({ timeout: 5000 }).catch(async (e) => { console.log('page:', await small.evaluate(() => document.body.innerHTML.slice(0, 900)), win()); throw e }), w = win(); return [Math.round(w.x + (r.x + r.width / 2) * f), Math.round(w.y + (r.y + r.height / 2) * f)] }

// ---------- the real mouse
const near = (a, b, d = 14) => Math.abs(a - b) <= d
if (mouse) {
  const head = await at('.talk-win header em')
  ps('drag', ...head, head[0] - 260, head[1] - 180); await sleep(500)
  let now = win(); check('it can be dragged by its title', near(now.x, first.x - 260) && near(now.y, first.y - 180), [first, now])
  const tip = await at('.talk-tip'); ps('drag', ...tip, tip[0] - 120, tip[1] - 60); await sleep(500)
  const second = win(); check('it can be dragged by its empty space', near(second.x, now.x - 120) && near(second.y, now.y - 60), [now, second])
  ps('click', ...(await at('.talk-win [aria-label="Shrink to a button"]'))); await until(() => win()?.w < 100 * f)
  const button = win(); check('it shrinks to a round button', button && button.w <= 70 * f && button.h <= 70 * f, button)
  await sleep(300); await small.screenshot({ path: `${out}/talk-mini.png`, omitBackground: true })
  const c = [button.x + Math.round(button.w / 2), button.y + Math.round(button.h / 2)]; ps('drag', ...c, c[0] - 200, c[1] - 100); await sleep(500)
  now = win(); check('the button can be dragged and stays a button', now.w === button.w && near(now.x, button.x - 200) && near(now.y, button.y - 100), [button, now])
  ps('click', now.x + Math.round(now.w / 2), now.y + Math.round(now.h / 2)); await until(() => win()?.w > 200 * f)
  now = win(); check('a click opens it again', near(now.w, first.w, 6), now)
  await sleep(400); const edge = [now.x + now.w - 2, now.y + now.h - 2]; ps('drag', ...edge, edge[0] + 90, edge[1] + 70); await sleep(600)
  const big = win(); check('it can be made larger by its corner', big.w > now.w + 50 && big.h > now.h + 30, [now, big])
  ps('click', ...(await at('.talk-win [aria-label="Close"]'))); await until(() => !win())
  check('the close button closes it', !win(), win())
  check('it opens again', await open()); await sleep(700)
  now = win(); check('at the same place and in the same size', near(now.x, big.x, 4) && near(now.y, big.y, 4) && near(now.w, big.w, 4) && near(now.h, big.h, 4), [big, now])
  const h2 = await at('.talk-win header em'); execFileSync('powershell', ['-NoProfile', '-Command', 'Start-Sleep -Milliseconds 100']); await small.evaluate(() => document.querySelector('.talk-win header').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))); void h2; await until(() => near(win().w, first.w, 6)); check('a double click brings the usual size back', near(win().w, first.w, 6) && near(win().h, first.h, 6), win())
}

// ---------- it hears, answers, writes and speaks
await small.evaluate(() => { window.__v = []; document.body.dataset.t = '1'; new MutationObserver(() => { const w = document.querySelector('.talk-win'); if (w && window.__v.at(-1) !== w.className) window.__v.push(w.className) }).observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true }) })
await small.fill('.talk-win input', 'Answer in FRENCH please'); await small.press('.talk-win input', 'Enter')
const said = await until(() => small.evaluate(() => document.querySelector('.talk-it')?.innerText), 15_000)
check('a typed question is answered in the window', /Bonjour/.test(said ?? ''), said)
const natural = await invoke(small, 'speech_order'); console.log('     voices:', natural.map((x) => x.name).join(' > '))
check('it speaks', !!(await until(() => small.evaluate(() => window.__v.some((c) => c.includes('speaking'))), 15_000)), await small.evaluate(() => window.__v))
check('the whole answer is written along with the voice', !!(await until(() => small.evaluate(() => /aider/.test(document.querySelector('.talk-it')?.innerText ?? '')), 25_000)))
await small.screenshot({ path: `${out}/talk-answer.png` })
// Now with the voice of the user: a tone stands in for the words
await invoke(page, 'settings_set', { patch: { sttEngine: id } }); await sleep(400)
if (!(await small.locator('.talk-win.off').count())) { await small.press('.talk-win input', 'Escape'); await until(() => small.evaluate(() => !!document.querySelector('.talk-win.off'))) }
await until(() => !win(), 5000); await open()
check('it listens', !!(await until(() => small.evaluate(() => !!document.querySelector('.talk-win.listening')))))
check('the spoken words are recognised and shown', !!(await until(() => small.evaluate(() => /Parle FRENCH/.test(document.querySelector('.talk-me')?.innerText ?? '')), 12_000)) && seen.heard > 0)
check('and answered', !!(await until(() => small.evaluate(() => /Bonjour/.test(document.querySelector('.talk-it')?.innerText ?? '')), 12_000)))
check('then it listens again', !!(await until(() => small.evaluate(() => !!document.querySelector('.talk-win.listening')), 25_000)))
// ---------- what went wrong until 1.4.0: noise became words, microphones stayed open, two windows spoke at once
await small.press('.talk-win input', 'Escape').catch(() => {}); await until(() => !win(), 5000); check('after the conversation no microphone is open', (await live(small)) === 0, await live(small))
{
  await small.evaluate(() => { window.__sound = 'noise' }); const before = seen.heard
  await open(); await until(() => small.evaluate(() => !!document.querySelector('.talk-win.listening'))); await sleep(9000)
  check('keyboard, fan and tones are not taken for words', seen.heard === before && (await small.evaluate(() => !document.querySelector('.talk-me'))), [before, seen.heard])
  check('without a voice it closes the microphone by itself', await until(async () => (await live(small)) === 0, 14_000), await live(small)); await until(() => !win(), 4000)
  await small.evaluate(() => { window.__sound = 'voice'; window.__slow = 900 }); await open(); await sleep(250); if (win()) await small.click('.talk-win [aria-label="Close"]'); await sleep(2500)
  check('closed while the microphone was still opening, it does not stay open', (await live(small)) === 0 && seen.heard === before, [await live(small), seen.heard])
  await small.evaluate(() => { window.__slow = 0; window.__sound = 'silent' }); await open(); await until(async () => (await live(small)) === 1, 6000)
  await page.evaluate(() => { window.__sound = 'silent' }); await page.locator('.composer .orb').click(); await until(async () => (await live(page)) === 1 && (await live(small)) === 0, 6000)
  check('two windows never listen at the same time', (await live(page)) === 1 && (await live(small)) === 0, [await live(page), await live(small)])
  await page.locator('.composer .orb').click(); await until(async () => (await live(page)) === 0); check('the button closes the microphone of the large window', (await live(page)) === 0)
}
{
  await invoke(page, 'settings_set', { patch: { ttsEngine: id, speakReplies: true, sttEngine: 'local' } }); await open(); await sleep(700); seen.said.length = 0
  const phrase = 'The weather in Kigali is fine and warm today'; await small.fill('.talk-win input', `DO speak_aloud ${JSON.stringify({ text: phrase })}`); await small.press('.talk-win input', 'Enter'); await until(() => seen.said.some((x) => x.includes('Kigali')), 12_000); await sleep(4000)
  check('with both windows open, each sentence is spoken once', seen.said.filter((x) => x.includes(phrase)).length === 1, seen.said)
  await small.click('.talk-win [aria-label="Close"]').catch(() => {}); await until(() => !win()); await invoke(page, 'settings_set', { patch: { ttsEngine: 'auto', speakReplies: false } }); await open(); await sleep(500)
}
await invoke(page, 'settings_set', { patch: { sttEngine: 'local' } })
await small.fill('.talk-win input', 'Tell me something LONG'); await small.press('.talk-win input', 'Enter')
if (!mouse) { await until(() => win()?.h > first.h + 40); check('it grows for a longer answer, but not without end', win().h > first.h + 20 && win().h <= 340 * f, win()) }
await small.press('.talk-win input', 'Escape'); await sleep(1200)
check('Escape ends the conversation and the window leaves', !(await until(() => win() === null ? false : win(), 1)) || !win(), win())
check('it can be opened a third time', await open()); await until(() => small.evaluate(() => !!document.querySelector('.talk-win')))
await small.click('.talk-win [aria-label="Close"]'); await until(() => !win()); check('and closed', !win())

// ---------- a natural voice for this computer: downloaded, unpacked, spoken, removed
{
  await invoke(page, 'voice_pack_install', { lang: 'sw' }).then(() => {}, (e) => console.log('     ', e)); const list = await invoke(page, 'voice_packs'); check('a voice for this computer can be installed', list.find((x) => x.lang === 'sw')?.ready === true && !list.find((x) => x.lang === 'fr').ready)
  const size = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('speech_say', { text: 'Habari yako rafiki, leo ni siku nzuri.', engine: 'here', lang: 'sw' }).then((b) => (b.byteLength ?? b.length), (e) => String(e?.message ?? e))); check('it speaks', size > 60_000, size)
  check('it is a backup for the online voices', (await invoke(page, 'speech_order')).map((x) => x.id).join() === 'natural,here,windows' || !(await invoke(page, 'speech_order')).some((x) => x.id === 'natural'), (await invoke(page, 'speech_order')).map((x) => x.id).join())
  await invoke(page, 'voice_pack_remove', { lang: 'sw' }); check('and leaves without a trace', !existsSync(join(dir, 'voices')))
}

// ---------- real files in the preview
{
  await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('window_action', { action: 'main/900' })); await page.waitForSelector('.me .file-look', { timeout: 10_000 })
  const dlg = page.locator('dialog.looking'), look = async (n) => { await page.locator('.me .file-look').nth(names.indexOf(n)).click(); await dlg.waitFor() }, shut = async () => { await dlg.locator('[aria-label="Close"]').click(); await dlg.waitFor({ state: 'detached' }) }
  const painted = (sel) => until(() => page.evaluate((sel) => [...document.querySelectorAll(sel)].some((i) => i.complete && i.naturalWidth > 0), sel), 15_000)
  if (names.includes('report.pdf')) {
    await page.locator('.cite').click(); await dlg.waitFor(); check('a mark in an answer opens the PDF at page 2', await until(async () => (await page.locator('.pv-num input').inputValue().catch(() => '')) === '2', 12_000)); check('its pages are drawn', await painted('.pv-sheet img')); await sleep(1500); await page.screenshot({ path: `${out}/talk-pdf.png` })
    const words = await until(() => page.evaluate(() => document.querySelector('.pv-words')?.innerText), 12_000); if (words) check('the words on the page can be marked', /Kigali|report/i.test(words), words.slice(0, 80)); else console.log('     text recognition is not installed on this machine')
    await shut()
  }
  await look('sales.csv'); await until(() => page.locator('.pv-tr').count()); check('a table shows its rows and sums', (await page.locator('.pv-tr').count()) > 10); await page.locator('.pv-tr.head button').nth(1).click(); await sleep(200); check('and its sum', /1[.,  ]?498[.,  ]?500/.test(await page.locator('.pv-data footer').innerText()), await page.locator('.pv-data footer').innerText()); await shut()
  await look('dot.png'); check('a picture is shown', await painted('.pv-sheet img')); await shut()
  await look('tone.wav'); check('a recording can be played', await until(() => page.evaluate(() => document.querySelector('.pv-media audio')?.duration > 0.9), 8000)); await shut()
  await look('plan.docx'); check('a Word document keeps its form', await until(() => page.evaluate(() => document.querySelector('.pv-paper h3')?.innerText === 'Our plan' && document.querySelector('.pv-paper b')?.innerText === 'must'), 8000)); await shut()
}

// ---------- dictating into another program and correcting marked text there, with the real shortcuts
if (w) {
  await invoke(page, 'settings_set', { patch: { sttEngine: id } }); await invoke(page, 'window_action', { action: 'minimize' })
  const box = () => ps('windows', w.pid).split(/\r?\n/).filter((l) => l.endsWith('Window for tests')).map((l) => l.split(' ').map(Number))[0], now = () => { for (;;) { try { const v = Object.fromEntries(readFileSync(state, 'utf8').split('\n').map((l) => l.split(/=(.*)/s).slice(0, 2))); if ('deleted' in v) return v } catch { /* it is being written */ } } }
  const front = () => execFileSync('powershell', ['-NoProfile', '-Command', "Add-Type -Namespace T -Name W -MemberDefinition '[DllImport(\"user32.dll\")] public static extern System.IntPtr GetForegroundWindow(); [DllImport(\"user32.dll\")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint p);'; $p = 0; [void][T.W]::GetWindowThreadProcessId([T.W]::GetForegroundWindow(), [ref]$p); (Get-Process -Id $p).ProcessName"], { encoding: 'utf8' }).trim()
  // The title bar gives the window the keyboard. Its first field has the cursor, and Tab goes to the next one.
  await small.evaluate(() => { window.__sound = 'voice'; window.__slow = 0 })
  const b = box(); ps('click', b[0] + 200, b[1] + 14); await sleep(400); ps('keys', 9); await sleep(200); const CTRL = 17, ALT = 18
  ps('keys', CTRL, ALT, 77)
  check('Ctrl+Alt+M: spoken words arrive in the other program', await until(() => now().city.startsWith('Parle FRENCH avec moi'), 25_000), now()); await small.screenshot({ path: `${out}/talk-dictate.png` })
  check('without taking its keyboard', front() === 'NxTestWindow', front())
  ps('keys', CTRL, ALT, 77); await until(() => !win(), 12_000); await sleep(800); const before = now().city
  ps('keys', CTRL, 65); await sleep(300); ps('keys', CTRL, ALT, 87)
  const read = await until(() => small.evaluate(() => document.querySelector('.talk-write blockquote')?.innerText), 12_000); check('Ctrl+Alt+W: exactly the marked text is read', read?.trim() === before.trim(), [read, before]); if (!read) console.log(await small.evaluate(() => document.querySelector('.talk-win')?.innerText), await invoke(small, 'helper_marked'), now(), front()); await small.locator('.talk-wishes button').first().click({ timeout: 4000 }); await small.waitForSelector('.talk-out', { timeout: 12_000 }); await small.screenshot({ path: `${out}/talk-write.png` })
  // A person clicks on the small window, which then has the keyboard.
  ps('click', ...(await at('.talk-do button')))
  check('and replaced by the better one', await until(() => now().city === ANSWERS.FRENCH, 9000), [now(), front()])
  await until(() => !win(), 5000); ps('click', b[0] + 200, b[1] + 14); await sleep(300); ps('keys', 9); await sleep(300); ps('keys', CTRL, ALT, 77); await sleep(9000); check('a password field is never written into', now().secret === '', now()); await small.click('.talk-win [aria-label="Close"]').catch(() => {})
  try { process.kill(w.pid) } catch { /* it has closed */ }
}
await invoke(page, 'window_action', { action: 'quit' }).catch(() => {}); await sleep(2500)
if (bad.length && existsSync(join(dir, 'nexus.log'))) console.log(readFileSync(join(dir, 'nexus.log'), 'utf8').slice(-2500))
try { app.kill() } catch { /* it has ended */ }
try { rmSync(dir, { recursive: true, force: true }) } catch { /* the browser may still hold a file */ }
console.log(`\n${pass} passed, ${bad.length} failed`); process.exit(bad.length ? 1 : 0)
