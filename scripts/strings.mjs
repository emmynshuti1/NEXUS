// Lists every translatable string, and checks that src/lib/fr.ts covers them. Usage: node scripts/strings.mjs [--list]
import { readdirSync, readFileSync } from 'node:fs'
const files = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(`${d}/${e.name}`) : /\.tsx?$/.test(e.name) ? [`${d}/${e.name}`] : []))
const keys = new Set()
const un = (s) => s.replace(/\\(.)/g, '$1')
for (const f of files('src').filter((f) => !f.endsWith('fr.ts'))) {
  const s = readFileSync(f, 'utf8')
  for (const m of s.matchAll(/(?<![\w.])t\(\s*'((?:[^'\\]|\\.)*)'/g)) keys.add(un(m[1]))
  for (const m of s.matchAll(/\bt\(\{([^}]*)\}\[/g)) for (const v of m[1].matchAll(/: '((?:[^'\\]|\\.)*)'/g)) keys.add(un(v[1]))
  for (const m of s.matchAll(/\? '([^']+)' : '([^']+)'\)/g)) if (m.input.slice(Math.max(0, m.index - 60), m.index).includes('t(')) { keys.add(m[1]); keys.add(m[2]) }
}
const extra = (f, re) => { for (const m of readFileSync(f, 'utf8').matchAll(re)) for (const g of m.slice(1)) if (g) keys.add(un(g)) }
extra('src/components/Shell.tsx', /\['(?:dashboard|assistant|system|activity)', '\w+', '(\w+)'\]/g)
extra('src/components/Dialogs.tsx', /\['(?:conversations|activity|tasks|notes|memories|metrics|workflows|folders|credentials)', '([^']+)', '([^']+)'\]/g)
extra('src/components/Dialogs.tsx', /\['(?:tasks|reminders|notes|prompts|workflows|documents|saved)', '\w+', '([^']+)'\]/g)
extra('src/components/Dialogs.tsx', /(?:systemCheck|openApp|openUrl|notify|note|task|wait|ask): \['([^']+)', '([^']*)'\]/g)
extra('src/components/Dialogs.tsx', /\b[mg]\('\w+', '([^']+)'/g)
extra('src/screens/Settings.tsx', /\['\w+', '\w+', '([^']+)', (?:\w+|\(\))/g)
extra('src/lib/commands.ts', /group: '([^']+)', label: '([^']+)'/g)
extra('src/lib/commands.ts', /icon: '\w+', label: '([^']+)', run/g)
extra('src/screens/Settings.tsx', /\w+: \['\w+', '([^']+)'\]/g)
extra('src/components/Guide.tsx', /title: '([^']+)', text: '([^']+)'/g)
extra('src/components/Guide.tsx', /^  \['\w+', '([^']+)', '([^']+)'\]/gm)
extra('src-tauri/src/actions.rs', /^ {4}"\w+" \w+ \w+ "([^"]+)" "([^"]+)"/gm)
extra('src-tauri/src/web.rs', /=> "([A-Z][^"]+)"/g)
extra('src-tauri/src/daily.rs', /"(?:serious|advice)", "([^"]+)"/g)
extra('src-tauri/src/actions.rs', /activity::info\(app, "\w+", "\w+", "\w+", "([^"]+)"/g)
extra('src/screens/Dashboard.tsx', /(?:completed|running|pending|failed|cancelled): '(\w+)'/g)
extra('src-tauri/src/tools.rs', /Def \{ name: "\w+", title: "([^"]+)"/g)
extra('src-tauri/src/tools.rs', /description: "([^"]+)" \}/g)
extra('src-tauri/src/local.rs', /note: "([^"]+)"/g)
extra('src-tauri/src/local.rs', /\("(?:great|good|slow|no)", "([^"]+)"\)/g)
for (const f of files('src-tauri/src').concat(readdirSync('src-tauri/src').filter((x) => x.endsWith('.rs')).map((x) => `src-tauri/src/${x}`))) extra(f, /activity::(?:info|warn)\(\s*&?app, "\w+", "\w+", "\w+", "([^"]+)"/g)
extra('src-tauri/src/lib.rs', /activity::(?:info|warn)\(&h, "\w+", "\w+", "\w+", "([^"]+)"/g)
extra('src-tauri/src/monitor.rs', /\("(?:cpu|memory|storage|battery)", [^"]*"([^"]+)"/g)
for (const k of ['SYSTEM', 'MONITOR', 'COMMAND', 'AI', 'INFO', 'TASK', 'WORKFLOW', 'MODEL', 'UPDATE', 'WARNING', 'ERROR', 'offline', 'blocked', 'preparing', 'downloading', 'verifying', 'testing', 'installing', 'Network connected', 'Network disconnected', 'User command executed', 'Message sent', 'System check completed with warnings', 'System check completed', 'Real-time telemetry started.', 'Ollama is ready.', 'Monitoring continued.', 'NEXUS may read documents in it.', 'API keys are not included.', 'A network connection is available.', 'The network connection was lost.']) keys.add(k)
for (const k of [...keys]) if (k.startsWith('#')) keys.delete(k)
for (const k of ['', 'https://', 'NEXUS', 'mode', 'checkbox', 'document', 'bolt']) keys.delete(k)
if (process.argv.includes('--list')) console.log([...keys].join('\n'))
else {
  const fr = readFileSync('src/lib/fr.ts', 'utf8')
  const have = new Set([...fr.matchAll(/^ {2}(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"|(\w+)): /gm)].map((m) => un(m[1] ?? m[2] ?? m[3])))
  const miss = [...keys].filter((k) => !have.has(k))
  console.log(`${keys.size} strings, ${miss.length} untranslated`)
  if (miss.length) { console.log(miss.slice(0, process.argv.includes('--all') ? 1e4 : 40).join('\n')); process.exitCode = 1 }
}
