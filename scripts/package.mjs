// Builds everything a release needs into release/: installer, single executable, portable archive and checksums.
import { execFileSync, execSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { homedir } from 'node:os'
import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
const v = JSON.parse(readFileSync('package.json', 'utf8')).version
for (const [f, re] of [['src-tauri/tauri.conf.json', /"version": "([^"]+)"/], ['src-tauri/Cargo.toml', /^version = "([^"]+)"/m]])
  if (readFileSync(f, 'utf8').match(re)[1] !== v) throw new Error(`${f} does not have version ${v}`)
// Compilers write source paths into panic and assertion messages. Published files must not name the person who built them.
const home = homedir(), cwd = process.cwd()
const env = {
  ...process.env,
  CARGO_ENCODED_RUSTFLAGS: [`--remap-path-prefix=${home}=~`, `--remap-path-prefix=${cwd}=nexus`].join('\x1f'),
  CFLAGS: `/d1trimfile:${home}\\`,
  CXXFLAGS: `/d1trimfile:${home}\\`,
}
execSync(`npx tauri ${process.argv.includes('--bundle-only') ? 'bundle' : 'build'} --bundles msi`, { stdio: 'inherit', env })
const exe = readFileSync('src-tauri/target/release/nexus-command-center.exe').toString('latin1').toLowerCase()
const user = home.split(/[\\/]/).pop().toLowerCase()
const leaks = [...exe.matchAll(/users[\\/]([^\\/\0]{1,30})[\\/][ -~]{0,60}/g)].filter((m) => m[1] === user)
if (leaks.length) throw new Error(`The executable contains ${leaks.length} personal paths, for example ${leaks[0][0]}`)
rmSync('release', { recursive: true, force: true })
mkdirSync('release/portable/NEXUS', { recursive: true })
const T = 'src-tauri/target/release'
const msi = readdirSync(`${T}/bundle/msi`).find((f) => f.endsWith('.msi') && f.includes(v))
copyFileSync(`${T}/bundle/msi/${msi}`, `release/NEXUS-Setup-x64-${v}.msi`)
copyFileSync(`${T}/nexus-command-center.exe`, `release/NEXUS-x64-${v}.exe`)
const P = 'release/portable/NEXUS'
copyFileSync(`${T}/nexus-command-center.exe`, `${P}/NEXUS.exe`)
copyFileSync('public/licenses.txt', `${P}/THIRD_PARTY_LICENSES.txt`)
copyFileSync('LICENSE', `${P}/LICENSE.txt`)
writeFileSync(`${P}/portable.txt`, 'While this file is next to NEXUS.exe, NEXUS keeps its data in the "data" folder beside it.\r\nDelete this file to use the normal location in your user profile.\r\n')
writeFileSync(`${P}/README.txt`, `NEXUS ${v} portable\r\n\r\nRun NEXUS.exe. Nothing is installed.\r\nRequires 64-bit Windows 10 (21H2 or later) or Windows 11 with the Microsoft Edge WebView2 Runtime, which Windows 11 includes.\r\nAPI keys are stored in Windows Credential Manager on each computer, not in this folder.\r\n`)
execFileSync('powershell', ['-NoProfile', '-Command', `Compress-Archive -Path release/portable/NEXUS -DestinationPath release/NEXUS-Portable-x64-${v}.zip -CompressionLevel Optimal`], { stdio: 'inherit' })
rmSync('release/portable', { recursive: true })
const sums = readdirSync('release').sort().map((f) => `${createHash('sha256').update(readFileSync(`release/${f}`)).digest('hex')}  ${f}`)
writeFileSync('release/SHA256SUMS.txt', `${sums.join('\n')}\n`)
console.log(sums.join('\n'))
