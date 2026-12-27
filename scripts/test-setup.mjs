// The first minutes of a new user, calendars, plugins and languages, in the real application with real downloads.
// node scripts/test-setup.mjs <NEXUS.exe> [--model file.gguf --engine file.zip]
// With --package <family name> the program runs as the installed package of the Microsoft Store.
// The two files spare a second download on a computer that has them already. Data goes into a folder of its own.
import { spawn } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { chromium } from 'playwright-core'

const exe = process.argv[2], opt = (n) => { const i = process.argv.indexOf(`--${n}`); return i > 0 ? process.argv[i + 1] : null }
const dir = mkdtempSync(join(tmpdir(), 'nexus-setup-')), data = join(dir, 'data'), port = 9334, MODEL = 'qwen3.5-0.8b'
let pass = 0; const bad = [], check = (name, v, info) => { if (v) { pass++; console.log('ok  ', name) } else { bad.push(name); console.log('FAIL', name, typeof info === 'string' ? info.slice(0, 700) : JSON.stringify(info)?.slice(0, 700)) } }

// A web server with a calendar that changes, a stand-in model that calls an action, and a service for a plugin
const day = (n, h) => { const d = new Date(); d.setDate(d.getDate() + n); d.setHours(h, 0, 0, 0); return d.toISOString().replace(/[-:]|\.\d+/g, '') }
let summary = 'Choir practice', gone = false
const seen = { asked: [], key: '' }
const sse = (res, list) => { res.writeHead(200, { 'content-type': 'text/event-stream' }); for (const d of list) res.write(`data: ${JSON.stringify({ choices: [{ index: 0, ...d }] })}\n\n`); res.end('data: [DONE]\n\n') }
const server = createServer((req, res) => {
  let body = ''; req.on('data', (c) => { body += c }); req.on('end', () => {
    if (req.url.startsWith('/cal.ics')) { if (gone) { res.writeHead(404); return res.end() } res.writeHead(200, { 'content-type': 'text/calendar' }); return res.end(`BEGIN:VCALENDAR\r\nX-WR-CALNAME:Village\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART:${day(1, 9)}\r\nDTEND:${day(1, 10)}\r\nSUMMARY:${summary}\r\nLOCATION:Hall\\, Kigali\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n`) }
    if (req.url.startsWith('/bus')) { seen.key = req.headers['x-key']; res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify([{ line: 'KG 205', stop: new URL(req.url, 'http://x').searchParams.get('stop'), minutes: 4 }])) }
    if (req.url.endsWith('/models')) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ data: [{ id: 'stand-in' }] })) }
    if (!body) { res.writeHead(404); return res.end() }
    const q = JSON.parse(body), last = q.messages.at(-1), text = typeof last.content === 'string' ? last.content : ''
    if (last.role === 'tool') return sse(res, [{ delta: { role: 'assistant', content: `RESULT ${last.content}` } }, { delta: {}, finish_reason: 'stop' }])
    const m = /DO (\w+) (\{[\s\S]*\})/.exec(text)
    if (m) return sse(res, [{ delta: { role: 'assistant', tool_calls: [{ index: 0, id: 'c1', type: 'function', function: { name: m[1], arguments: m[2] } }] } }, { delta: {}, finish_reason: 'tool_calls' }])
    // Translating: every text comes back between marks, one of them with a lost placeholder
    if (text.includes('number|translation')) { seen.asked.push(text); const l = [...text.matchAll(/^(\d+)\|(.*)$/gm)]; return sse(res, [{ delta: { role: 'assistant', content: l.map(([, n, x], i) => { const t = x.replace(/\s+\[[^\]]*\]$/, ''); return `${n}|‹${i === 3 ? t.replace(/\{\w+\}/g, '') : t}›` }).join('\n') } }, { delta: {}, finish_reason: 'stop' }]) }
    sse(res, [{ delta: { role: 'assistant', content: 'Hello.' } }, { delta: {}, finish_reason: 'stop' }])
  })
})
await new Promise((ok) => server.listen(0, '127.0.0.1', ok))
const web = `http://127.0.0.1:${server.address().port}`

let app
async function start() {
  const family = opt('package')
  // Windows starts a package itself and passes no variables on, so a command window inside the package sets them.
  // Without the usual folders NEXUS does not find an Ollama of this computer, as with a new customer.
  if (family) app = spawn('powershell', ['-NoProfile', '-Command', `Invoke-CommandInDesktopPackage -PackageFamilyName '${family}' -AppId NEXUS -Command cmd.exe -Args '/c "set PATH=%SystemRoot%\\System32;%SystemRoot%;%SystemRoot%\\System32\\WindowsPowerShell\\v1.0&&set LOCALAPPDATA=${dir}&&set NEXUS_DATA_DIR=${data}&&set NEXUS_TEST_PORT=${port}&&start /b "" "${exe}""'`], { stdio: 'inherit' })
  else app = spawn(exe, [], { env: { ...process.env, NEXUS_DATA_DIR: data, NEXUS_TEST_PORT: String(port) }, stdio: 'ignore' })
  for (let i = 0; i < 160; i++) {
    try { const b = await chromium.connectOverCDP(`http://127.0.0.1:${port}`), p = b.contexts()[0].pages().find((x) => !/view=/.test(x.url())); if (p) { await p.waitForFunction(() => (document.querySelector('.app main') || document.querySelector('.guide')) && !document.querySelector('.splash'), null, { timeout: 60_000 }); return p } } catch { /* not yet */ }
    await new Promise((r) => setTimeout(r, 750))
  }
  throw new Error(`NEXUS did not start\n${existsSync(join(data, 'nexus.log')) ? readFileSync(join(data, 'nexus.log'), 'utf8') : ''}`)
}
const stop = async (p) => { await p.evaluate(() => window.__TAURI_INTERNALS__.invoke('window_action', { action: 'quit' })).catch(() => {}); await new Promise((r) => { app.once('exit', r); setTimeout(r, 10_000) }) }
let page = await start()
const call = (c, a) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).catch((e) => ({ failed: e.message ?? String(e), code: e.code })), [c, a])
const until = async (f, sec = 60) => { const t = Date.now(); for (;;) { const v = await f(); if (v || Date.now() - t > sec * 1000) return v; await new Promise((r) => setTimeout(r, 250)) } }
const PIC = process.env.PICTURES, pic = async (n) => { if (PIC) await page.screenshot({ path: join(PIC, `setup-${n}.png`) }) }

// ---------- a new user
if (opt('package')) { const i = await call('app_info'); check('NEXUS knows that it comes from the Store', i.store === true && i.installed === false, i) }
check('the guide greets a new user', await page.locator('.guide').isVisible())
const leave = async () => { if (await page.locator('.guide').count()) await page.locator('.guide footer .link').click(); await page.waitForTimeout(300) }
process.on('uncaughtException', (e) => { console.log('FAIL the test ended early:', String(e.message).slice(0, 400)); app?.kill(); process.exit(1) }); process.on('unhandledRejection', (e) => { throw e })
const primary = () => page.locator('.guide footer .btn.primary')
await primary().click(); await page.waitForSelector('.su-ways, .su-ready'); await pic('guide')
const before = await call('setup_check'); check('nothing is ready at first', before.ready === false && before.offers.filter((o) => o.recommended).length === 1, before)
check('a wrong key is refused and not kept', /recognise/.test((await call('setup_connect', { key: 'hello' })).failed) && !(await call('providers_list')).length)
const wrong = await call('setup_connect', { key: `AIzaSy${'x'.repeat(33)}` }); check('a key that Google refuses is not kept', !!wrong.failed && !(await call('providers_list')).length, wrong)
if (opt('model')) { mkdirSync(join(data, 'engine', 'models'), { recursive: true }); copyFileSync(opt('model'), join(data, 'engine', 'models', `${MODEL}.gguf.part`)); copyFileSync(opt('engine'), join(data, 'engine', 'llama-b13722-bin-win-cpu-x64.zip.part')) }
await page.locator('.su-way select').selectOption(MODEL); await page.locator('.su-way .btn.primary').click()
if (!opt('model')) { // closing NEXUS in the middle of the download
  await until(async () => existsSync(join(data, 'engine', 'models', `${MODEL}.gguf.part`)), 120); await page.waitForTimeout(1500); await pic('download'); await stop(page)
  check('the interrupted part is kept', existsSync(join(data, 'engine', 'models', `${MODEL}.gguf.part`))); page = await start()
  check('the wish is remembered', (await call('setup_check')).wish === MODEL)
  await leave()
  if (!(await until(() => page.evaluate(() => /MB|GB/.test(document.querySelector('.toast')?.textContent ?? '')), 30))) { await stop(page); page = await start() }
  check('the download goes on by itself', await until(() => page.evaluate(() => /MB|GB/.test(document.querySelector('.toast')?.textContent ?? '') || !!document.querySelector('.setup-banner')), 40))
}
const ready = await until(async () => { const s = await call('setup_check'); return s.ready && s }, 900); check('the model is installed, tested and active', ready?.model === MODEL && ready.local && !ready.wish, ready)
await leave(); await page.keyboard.press('Escape')
await call('settings_set', { patch: { firstRunDone: true, seenVersion: (await call('app_info')).version, updateCheck: false, notifications: false, splash: false } })
const reply = async (text, conversation = null) => {
  const r = await call('chat_send', { args: { conversationId: conversation, text, attachments: [], provider: null, model: null, private: false } }); if (r.failed) return r
  return until(async () => { const yes = page.locator('dialog[open] .approval'); if (await yes.count()) { seen.approval = await page.locator('dialog[open]').last().innerText(); await page.locator('dialog[open] .dialog-foot .btn').last().click().catch(() => {}) } const m = (await call('messages_list', { conversation: r.conversationId, before: null, limit: 1 })).at(-1); return m.role === 'assistant' && m.status !== 'streaming' && m }, 240)
}
const t0 = Date.now(), a = await reply('What is the capital of France? Answer with one word.'); // A laptop on battery is several times slower, so the later answers are compared with this one.
const firstAnswer = Date.now() - t0; check('the light engine answers', a?.status === 'ok' && /Paris/i.test(a.content), a); console.log(`     first answer after ${((Date.now() - t0) / 1000).toFixed(1)} s: ${a?.content?.slice(0, 80)}`)
const t1 = Date.now(), b = await reply('And of Italy? One word.', a?.conversationId), s1 = (Date.now() - t1) / 1000; check('and remembers the conversation', /Rom|Mil|Nap|Ven|Flor/i.test(b?.content ?? ''), b); check('what has been read is not read again', b?.firstTokenMs < 6000, b?.firstTokenMs); console.log(`     second answer after ${s1.toFixed(1)} s`)
// A small model is shown no actions when it is only asked something, and those that fit when something has to be done.
const talk = await reply('Who wrote Hamlet?'); check('a question about the world starts no action', talk?.status === 'ok' && !talk.tools.length && talk.content.length > 3, talk); console.log(`     Who wrote Hamlet? ${talk?.content.slice(0, 80).replace(/\n/g, ' ')} (${talk?.firstTokenMs} ms)`)
const deed = await reply('Make a note: buy milk'); check('a wish is told apart', deed?.status === 'ok' && deed.tools.every((x) => /note/.test(x.name)), deed); console.log(`     Make a note: ${deed?.tools.map((x) => `${x.name} ${x.status}`).join() || deed?.content.slice(0, 80)}`)
await page.reload(); await page.waitForSelector('.app main'); await page.waitForTimeout(600); await pic('ready')

// ---------- calendars
const id = await call('provider_save', { config: { id: '', kind: 'compatible', name: 'Stand-in', baseUrl: `${web}/v1` }, key: null }); await call('settings_set', { patch: { defaultProvider: id, defaultModel: 'stand-in' } })
const act = async (name, args, want, conversation) => { const m = await reply(`DO ${name} ${JSON.stringify(args)}`, conversation); check(`action ${name}`, m?.tools?.[0]?.status === 'ok' && want.test(m.content), m?.content ?? m); return m?.content ?? '' }
const cal = await call('calendar_subscribe', { url: `${web}/cal.ics`, name: '' }); check('an address becomes a calendar', typeof cal === 'number' && (await call('calendar_list')).calendars[0].name === 'Village', cal)
const span = { from: Date.now(), to: Date.now() + 3 * 86_400_000 }; check('its events are there', (await call('calendar_events', span)).some((e) => e.title === 'Choir practice' && e.place === 'Hall, Kigali'))
summary = 'Choir concert'; await call('calendar_sync', { id: cal }); check('a change arrives', (await call('calendar_events', span)).map((e) => e.title).join() === 'Choir concert')
gone = true; const e = await call('calendar_sync', { id: cal }); check('a lost address keeps the events and says so', !!e.failed && (await call('calendar_events', span)).length === 1 && !!(await call('calendar_list')).calendars[0].error, e)
check('the secret address is not in the database', !readFileSync(join(data, 'nexus.db')).includes('/cal.ics') && !(existsSync(join(data, 'nexus.db-wal')) && readFileSync(join(data, 'nexus.db-wal')).includes('/cal.ics')))
const hol = await call('calendar_holidays', { country: 'rw', name: '' }); check('holidays of Rwanda', typeof hol === 'number' && (await call('calendar_events', { from: Date.now(), to: Date.now() + 366 * 86_400_000 })).filter((x) => x.calendar === hol).length > 5, hol)
const tomorrow = new Date(Date.now() + 86_400_000), iso = `${tomorrow.getFullYear()}-${String(tomorrow.getMonth() + 1).padStart(2, '0')}-${String(tomorrow.getDate()).padStart(2, '0')}`
await act('create_event', { title: 'Dentist', start: `${iso}T14:00`, minutes: 30, place: 'Remera' }, /Dentist/); const l = await act('list_events', { from: iso }, /Dentist[\s\S]*Remera/); await act('find_free_time', { day: iso, from: '13:00', to: '16:00', minutes: 60 }, /14:30–16:00/); await act('find_event', { words: 'choir' }, /concert/); await act('delete_event', { id: +(/(\d+): [^\n]*Dentist/.exec(l)?.[1] ?? 0) }, /Dentist/)
const soon = Date.now() + 40_000; await call('event_save', { event: { title: 'Soon it begins', start: soon, end: soon + 60_000, alarm: 0 } }); check('an event reminds at its time', await until(() => page.evaluate(() => [...document.querySelectorAll('.toast')].some((t) => t.textContent.includes('Soon it begins'))), 80))
await page.keyboard.press('Control+Shift+D'); await page.waitForSelector('.cal-body'); await page.waitForTimeout(500); await pic('calendar'); await page.keyboard.press('Escape')

// ---------- plugins
await call('plugin_add', { id: 'fun' }); await call('plugin_add', { id: 'space' }); await act('fun_joke', {}, /joke/); await act('space_station', {}, /latitude/)
const mine = await call('plugin_install', { source: 'own', text: null, manifest: { name: 'Bus times', description: 'Next buses', options: [{ id: 'address', label: 'Address' }, { id: 'key', label: 'Key', secret: true }], actions: [{ name: 'next', title: 'Next buses', description: 'Next buses at a stop.', parameters: { stop: { type: 'string', description: 'Stop' } }, required: ['stop'], request: { url: '{option.address}/bus', query: { stop: '{stop}' }, headers: { 'X-Key': '{option.key}' } } }] } })
check('an own plugin waits for its key', (await call('plugins_list')).installed.find((p) => p.id === mine)?.missing.length === 2, mine); await call('plugin_change', { id: mine, patch: { options: { address: web, key: 's3cret' } } })
seen.approval = ''; await act(`${mine}_next`, { stop: 'Remera & Co' }, /KG 205[\s\S]*Remera & Co/); check('it asked first and used the key', seen.key === 's3cret' && /Next buses/.test(seen.approval), seen); check('the key is not in the database', !readFileSync(join(data, 'nexus.db')).includes('s3cret') && (await call('plugins_list')).installed.find((p) => p.id === mine).optionsSet.key === 'saved')
const wiki = await call('plugin_add', { id: 'deepwiki' }), w = (await call('plugins_list')).installed.find((p) => p.id === wiki); check('a server in the internet offers its actions', w?.tools.length > 0 && !w.error, w ?? wiki)
const ps = join(dir, 'server.ps1'); writeFileSync(ps, `while ($null -ne ($l = [Console]::In.ReadLine())) { $m = $l | ConvertFrom-Json; if ($null -eq $m.id) { continue }
  if ($m.method -eq 'initialize') { $r = '{"protocolVersion":"2025-06-18","capabilities":{}}' } elseif ($m.method -eq 'tools/list') { $r = '{"tools":[{"name":"echo","description":"Says it again.","inputSchema":{"type":"object","properties":{"t":{"type":"string"}},"required":["t"]}}]}' } elseif ($m.method -eq 'tools/call') { $r = '{"content":[{"type":"text","text":"you said ' + $m.params.arguments.t + '"}]}' } else { [Console]::Out.WriteLine('{"jsonrpc":"2.0","id":' + $m.id + ',"error":{"code":-32601,"message":"unknown"}}'); continue }
  [Console]::Out.WriteLine('{"jsonrpc":"2.0","id":' + $m.id + ',"result":' + $r + '}') }`)
const text = JSON.stringify({ mcpServers: { local: { command: 'powershell', args: ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ps] } } }), read = await call('plugin_read', { text }), prog = await call('plugin_install', { manifest: read[0], source: 'file', text }); await act(`${prog}_echo`, { t: 'hello' }, /you said hello/)
await call('settings_set', { patch: { localOnly: true } }); const off = await reply('DO fun_joke {}'); check('local-only mode stops plugins of the internet', off?.tools?.[0]?.status !== 'ok', off); await call('settings_set', { patch: { localOnly: false } })
for (const p of ['fun', 'space', mine, wiki, prog]) await call('plugin_remove', { id: p }); check('removed plugins are gone', !(await call('plugins_list')).installed.length && /no tool|Unknown/i.test((await reply('DO fun_joke {}'))?.content ?? ''))

// ---------- languages
await call('settings_set', { patch: { language: 'rw' } }); await page.waitForTimeout(800); check('another language is written', await page.evaluate(() => document.documentElement.lang === 'rw')); await pic('rw')
const n = await call('language_improve', { code: 'to', everything: true }), to = await call('language_pack', { code: 'to' }); check('the own model completes a language', n > 2500 && to.includes('\t‹') && seen.asked[0].includes('into Tongan') && seen.asked.some((x) => x.includes('|Clear   [')), n); check('texts with a lost placeholder are not taken', to.split('\n').filter((x) => x.includes('\t')).every((x) => !/‹[^›]*$/.test(x)) && (await call('language_info')).find((x) => x.code === 'to').done < 100)
await call('language_correct', { code: 'rw', key: 'Settings', text: 'Igenamiterere ryanjye' }); check('a correction goes first', (await call('language_pack', { code: 'rw' })).trim().endsWith('Igenamiterere ryanjye')); await call('settings_set', { patch: { language: 'en' } })

// ---------- everything again after a restart
await call('settings_set', { patch: { defaultProvider: 'engine', defaultModel: MODEL } }); await stop(page); page = await start(); check('calendars survive a restart', (await call('calendar_list')).calendars.length === 3)
const c = await reply('Say hello.'); check('the engine starts again by itself', c?.status === 'ok' && c.content.length > 1, c); check('and answers soon after a restart', c?.firstTokenMs < Math.max(12_000, firstAnswer * 0.6), c?.firstTokenMs); console.log(`     first word after a restart: ${c?.firstTokenMs} ms`)
const rm = await call('engine_remove', { model: MODEL }); if (rm?.failed) console.log('     ', rm.failed); check('the model can be removed completely', !existsSync(join(data, 'engine')) && !(await call('setup_check')).ready, [existsSync(join(data, 'engine')) && readdirSync(join(data, 'engine')), await call('setup_check')])
for (const k of (await call('calendar_list')).calendars) await call('calendar_remove', { id: k.id }); await stop(page)
console.log(`${pass} passed, ${bad.length} failed`)
server.close()
try { rmSync(dir, { recursive: true, force: true }) } catch { /* a file may still be open */ }
process.exit(bad.length ? 1 : 0)
