// Test helper: runs an expression in the running desktop application through its debugging port.
// node scripts/drive.mjs <port> <file.js> [screenshot.png]
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
const [port, file, shot] = process.argv.slice(2)
const b = await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
const page = b.contexts()[0].pages().find((p) => !p.url().includes('quick')) ?? b.contexts()[0].pages()[0]
const fn = new Function('page', 'b', `return (async () => { ${readFileSync(file, 'utf8')} })()`)
const r = await fn(page, b)
if (r !== undefined) console.log(typeof r === 'string' ? r : JSON.stringify(r, null, 1))
if (shot) await page.screenshot({ path: shot })
process.exit(0)
