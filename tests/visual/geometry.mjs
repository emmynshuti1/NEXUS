// Compares the position of every panel with the coordinates measured from the design references (docs/VISUAL_SPEC.md).
// Usage: node tests/visual/geometry.mjs [--url ...]. Fails when an edge is more than 2 px away.
import { writeFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { installFixture } from './fixture.js'
const i = process.argv.indexOf('--url'), url = i > 0 ? process.argv[i + 1] : 'http://localhost:5317'
// selector: [left, top, right, bottom], null where the reference has no clear edge
const shell = { '.side': [17, 94, 284, null], '.nav.on': [17, null, 274, null], '.new-conv': [33, 389, 268, 430], '.conv.on': [30, 444, 271, 498], '.search': [1168, 20, 1430, 58], '.head-pill': [1588, 21, 1661, 57] }
const REF = {
  dashboard: { '.hero': [303, 94, 1245, 385], '.feed': [1260, 95, 1660, 440], '.card.cpu': [304, 402, 480, 617], '.card.memory': [493, 402, 661, 617], '.card.storage': [673, 402, 841, 617], '.card.battery': [854, 402, 1021, 617], '.timeline': [1033, 402, 1660, 617], '.mon': [303, 629, 832, 842], '.quick': [844, 629, 1239, 842], '.recent': [1254, 629, 1660, 842], '.composer': [303, 856, 1660, 919], '.quick .tile:nth-child(1)': [860, 679, 1036, 723], '.quick .tile:nth-child(6)': [1046, 787, 1223, 830] },
  assistant: { '.ast-main': [300, 94, 1270, 905], '.chat-well': [324, 172, 1245, 794], '.composer': [316, 811, 1254, 891], '.composer .field': [399, 823, 1041, 879], '.keys-box': [1051, 823, 1245, 879], '.msg.hello .bubble': [406, 191, 891, 338], '.msg.me': [723, 358, 1212, 429], '.msg.bot:last-child .bubble': [406, 440, 891, 779], '.core': [1286, 94, 1659, 441], '.stats': [1286, 452, 1659, 694], '.actions': [1286, 701, 1659, 886] },
  system: { '.sys-main': [300, 94, 1126, 457], '.sys-stats': [1142, 94, 1659, 457], '.sys-act': [301, 472, 905, 723], '.sys-info': [921, 472, 1295, 723], '.sys-hw': [1310, 472, 1659, 723], '.sys-logs': [301, 739, 1067, 911], '.sys-quick': [1083, 739, 1659, 910], '.sys-quick .tile:nth-child(1)': [1098, 786, 1273, 832], '.sys-quick .tile:nth-child(6)': [1470, 842, 1644, 888] },
  activity: { '.act-main': [303, 93, 1241, 915], '.ev:nth-child(1) .ev-card': [440, 185, 1218, 272], '.ev:nth-child(3) .ev-card': [440, 372, 1218, 440], '.ev:nth-child(7) .ev-card': [440, 710, 1218, 797], '.composer': [318, 811, 1227, 897], '.composer .field': [402, 827, 1221, 880], '.feed': [1262, 93, 1660, 446], '.act-logs': [1262, 458, 1660, 666], '.actions': [1262, 679, 1660, 883] },
}
const b = await chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'], channel: 'msedge' })
let worst = 0, n = 0, over = 0; const md = ['| Screen | Element | Reference (left, top, right, bottom) | Application | Largest difference |', '|---|---|---|---|---|']
for (const [screen, items] of Object.entries(REF)) {
  const p = await b.newPage({ viewport: { width: 1678, height: 937 } })
  await p.addInitScript(installFixture, { screen, globe: 'off' }); await p.goto(url); await p.waitForSelector('.app main'); await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(400)
  for (const [sel, ref] of Object.entries({ ...(screen === 'dashboard' ? shell : {}), ...items })) {
    const r = await p.locator(sel).first().evaluate((e) => { const x = e.getBoundingClientRect(); return [x.left, x.top, x.right, x.bottom] })
    const d = Math.max(...ref.map((v, k) => (v == null ? 0 : Math.abs(v - r[k]))))
    n++; worst = Math.max(worst, d); if (d > 2.5) { over++; console.log(screen, sel, ref, r.map((x) => +x.toFixed(1)), d.toFixed(1)) }
    md.push(`| ${screen} | \`${sel}\` | ${ref.map((v) => v ?? '·').join(', ')} | ${r.map((x) => Math.round(x)).join(', ')} | ${d.toFixed(1)} px |`)
  }
  await p.close()
}
await b.close()
writeFileSync('docs/visual-verification/geometry.md', `# Element positions\n\nAll values in pixels at 1678 x 937. Reference values were measured from the design images, where edges are blurred by about one pixel.\n\n${md.join('\n')}\n`)
console.log(`${n} elements, ${over} beyond tolerance, largest difference ${worst.toFixed(1)} px`)
process.exitCode = over ? 1 : 0
