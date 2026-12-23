// Renders scripts/icon.svg with the installed Edge and writes the icon set used by the app and the installer.
import { chromium } from 'playwright-core'
import { readFileSync, writeFileSync } from 'node:fs'
const svg = readFileSync('scripts/icon.svg', 'utf8')
const b = await chromium.launch({ channel: 'msedge' })
const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
const shot = async (n) => {
  const p = await b.newPage({ viewport: { width: n, height: n } })
  await p.setContent(`<style>*{margin:0}svg{display:block;width:${n}px;height:${n}px}</style>${svg}`)
  const png = await p.screenshot({ omitBackground: true })
  await p.close()
  return png
}
const pngs = []
for (const n of sizes) pngs.push(await shot(n))
writeFileSync('src-tauri/icons/icon.png', await shot(512))
writeFileSync('src-tauri/icons/32x32.png', pngs[3])
writeFileSync('src-tauri/icons/128x128.png', pngs[7])
await b.close()
// ICO container with PNG entries
const head = Buffer.alloc(6 + 16 * sizes.length)
head.writeUInt16LE(1, 2)
head.writeUInt16LE(sizes.length, 4)
let off = head.length
sizes.forEach((n, i) => {
  const o = 6 + 16 * i
  head[o] = head[o + 1] = n % 256
  head.writeUInt16LE(1, o + 4)
  head.writeUInt16LE(32, o + 6)
  head.writeUInt32LE(pngs[i].length, o + 8)
  head.writeUInt32LE(off, o + 12)
  off += pngs[i].length
})
writeFileSync('src-tauri/icons/icon.ico', Buffer.concat([head, ...pngs]))
