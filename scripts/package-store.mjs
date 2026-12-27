// Builds the package for the Microsoft Store into release-store/. The Store signs it, so it is not signed here.
// store/identity.json holds name, publisher and publisherDisplayName from Partner Center, Product identity.
// --keep uses the program that was built last.
import { execFileSync, execSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { chromium } from 'playwright-core'

const v = JSON.parse(readFileSync('package.json', 'utf8')).version
if (!/^[1-9]\d*\.\d+\.\d+$/.test(v)) throw new Error(`The Store does not accept version ${v}`)
if (!existsSync('store/identity.json')) throw new Error('store/identity.json is missing')
const id = JSON.parse(readFileSync('store/identity.json', 'utf8'))
const built = 'src-tauri/target/release/nexus-command-center.exe'
const home = homedir(), cwd = process.cwd()
if (!process.argv.includes('--keep')) {
  const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: [`--remap-path-prefix=${home}=~`, `--remap-path-prefix=${cwd}=nexus`].join('\x1f'), CFLAGS: `/d1trimfile:${home}\\`, CXXFLAGS: `/d1trimfile:${home}\\` }
  execSync('npx tauri build --no-bundle', { stdio: 'inherit', env })
}
const user = home.split(/[\\/]/).pop().toLowerCase()
if (readFileSync(built).toString('latin1').toLowerCase().includes(`users\\${user}\\`)) throw new Error('The program contains personal paths')

const kits = 'C:/Program Files (x86)/Windows Kits/10/bin'
const kit = readdirSync(kits).filter((d) => existsSync(`${kits}/${d}/x64/makeappx.exe`)).sort().pop()
const tool = (name, ...args) => execFileSync(`${kits}/${kit}/x64/${name}.exe`, args, { stdio: ['ignore', 'ignore', 'inherit'] })

const out = 'release-store', L = `${out}/layout`
rmSync(out, { recursive: true, force: true })
mkdirSync(`${L}/Assets`, { recursive: true })
copyFileSync(built, `${L}/NEXUS.exe`)
copyFileSync('LICENSE', `${L}/LICENSE.txt`)
copyFileSync('public/licenses.txt', `${L}/THIRD_PARTY_LICENSES.txt`)
const xml = (s) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`)
const fill = { ...id, version: `${v}.0` }
writeFileSync(`${L}/AppxManifest.xml`, readFileSync('store/AppxManifest.xml', 'utf8').replace(/\{(\w+)\}/g, (m, k) => (fill[k] ? xml(fill[k]) : m)))

// The icon in every size Windows asks for. `part` is how much of the height it fills.
const icon = `data:image/png;base64,${readFileSync('src-tauri/icons/icon.png').toString('base64')}`
const b = await chromium.launch({ channel: 'msedge' })
const page = await b.newPage()
const draw = async (name, w, h, part) => {
  await page.setViewportSize({ width: w, height: h })
  const n = Math.round(h * part)
  await page.setContent(`<body style="margin:0;display:grid;place-items:center;height:100vh"><img src="${icon}" width="${n}" height="${n}">`)
  await page.locator('img').evaluate((i) => i.decode())
  await page.screenshot({ path: `${L}/Assets/${name}.png`, omitBackground: true })
}
for (const s of [100, 125, 150, 200, 400]) {
  const k = (n) => Math.round((n * s) / 100)
  await draw(`StoreLogo.scale-${s}`, k(50), k(50), 1)
  await draw(`Square44x44Logo.scale-${s}`, k(44), k(44), 1)
  await draw(`Square150x150Logo.scale-${s}`, k(150), k(150), 0.66)
  await draw(`Wide310x150Logo.scale-${s}`, k(310), k(150), 0.66)
}
for (const s of [16, 20, 24, 30, 32, 36, 40, 44, 48, 60, 64, 72, 80, 96, 256]) for (const f of ['', '_altform-unplated', '_altform-lightunplated']) await draw(`Square44x44Logo.targetsize-${s}${f}`, s, s, 1)
// The picture the Store page itself shows.
await draw('../../store-logo-300', 300, 300, 1)
await b.close()

const abs = (p) => `${cwd}\\${p.replaceAll('/', '\\')}`
tool('makepri', 'createconfig', '/cf', abs(`${out}/pri.xml`), '/dq', 'en-US', '/o')
// One index for all sizes, because the package is not split by them.
writeFileSync(`${out}/pri.xml`, readFileSync(`${out}/pri.xml`, 'utf8').replace(/<packaging>[\s\S]*?<\/packaging>/, ''))
tool('makepri', 'new', '/pr', abs(L), '/cf', abs(`${out}/pri.xml`), '/mn', abs(`${L}/AppxManifest.xml`), '/of', abs(`${L}/resources.pri`), '/o')
rmSync(`${out}/pri.xml`)
const file = `${out}/NEXUS-Store-x64-${v}.msix`
tool('makeappx', 'pack', '/d', abs(L), '/p', abs(file), '/o')
console.log(file)
