/* Deterministic data for visual comparison and interface tests. It is injected into the page from outside and replaces
   the IPC bridge. Nothing in src/ imports it and it is not part of any build. */
export function installFixture(opts = {}) {
  const NOW = new Date(2025, 5, 16, 11, 18, 21).getTime()
  const at = (h, m, s = 0, d = 0) => new Date(2025, 5, 16 - d, h, m, s).getTime()
  if (opts.freeze !== false) {
    const Real = Date
    window.Date = class extends Real { constructor(...a) { a.length ? super(...a) : super(NOW) } static now() { return NOW } }
  }
  const settings = { language: opts.language ?? 'en', userName: '', startScreen: opts.screen ?? 'dashboard', autostart: false, startMinimized: false, closeToTray: false, hour12: true, notifications: true, notifyReplies: true, firstRunDone: opts.firstRun ? false : true, uiScale: 1, textScale: 1, glow: 1, globeQuality: opts.globe ?? 'high', animations: false, reducedMotion: 'on', highContrast: false, hardwareAcceleration: true, defaultProvider: 'ollama', defaultModel: 'gemma3:4b', temperature: null, topP: null, maxTokens: 4096, contextTokens: 8192, effort: 'default', persona: '', memoryEnabled: true, toolsEnabled: true, knowledgeEnabled: false, toolPermissions: {}, autoStartRuntime: true, keepAlive: '5m', gpuLayers: null, modelDirs: [], micId: '', sttEngine: 'local', sttModel: 'base', sttLanguage: 'auto', speakReplies: true, ttsVoice: '', ttsRate: 1, voiceMode: 'toggle', voiceActivation: false, localOnly: false, saveConversations: true, retentionDays: 0, diagnostics: false, pollMs: 2000, historyDays: 30, tempUnit: 'C', alerts: true, cpuAlert: 95, memAlert: 92, diskAlert: 95, batteryAlert: 15, updateCheck: true, updatePrereleases: false, shortcuts: { newConversation: 'Ctrl+N', clearChat: 'Ctrl+L', search: 'Ctrl+K', dashboard: 'Ctrl+1', assistant: 'Ctrl+2', system: 'Ctrl+3', activity: 'Ctrl+4', settings: 'Ctrl+,', voice: 'Ctrl+M', quickAssistant: 'Ctrl+Alt+Space' }, ...opts.settings }
  const G = 1073741824, M = 1048576
  const wave = [3, 3, 2.4, 5.2, 6.4, 4.8, 3.4, 2.6, 2.4, 1.6, 2.2, 4.6, 4.8, 4.2, 4.4, 3.8, 2, 2.8, 3.2, 4.2, 6.2, 7.6, 6, 5]
  const recent = wave.concat(wave.slice(0, 4)).slice(-24).map((v, i, a) => ({ ts: NOW - (a.length - 1 - i) * 2000, cpu: 8 + v, cpuMhz: 3200, mem: 30 + v, memUsed: 2.7 * G, memTotal: 8 * G, disk: 41 + ((v * 7) % 3) * 0.3, diskUsed: 52.3 * G, diskTotal: 128 * G, diskActive: 10 + v, netDown: 12.4 * M, netUp: 3.7 * M, battery: { percent: 82 + ((v * 5) % 4) * 0.5, charging: true, plugged: true, secondsLeft: null }, gpu: 12, temp: 52, uptime: 102720 }))
  const last = { ...recent.at(-1), cpu: 12, mem: 34, disk: 41, battery: { percent: 82, charging: true, plugged: true, secondsLeft: null } }
  if (opts.screen !== 'system') Object.assign(last, { netDown: 2 * M, netUp: 0.4 * M })
  recent[recent.length - 1] = last
  if (opts.screen === 'system') {
    const top = [80, 58, 72, 50, 66, 60, 68, 90, 64, 58, 72, 92, 80, 92], low = [40, 32, 42, 32, 38, 46, 38, 46, 42, 40, 46, 56, 42, 40]
    // the small chart shows its own shape; gauges read the last sample only
    recent.splice(0, recent.length - 1, ...top.map((t, i) => ({ ...last, ts: NOW - (top.length - i) * 2000, mem: t, cpu: low[i], disk: 41 + wave[i] / 4, battery: { percent: 82 + wave[i + 3] / 4, charging: true, plugged: true, secondsLeft: null } })))
  }
  const hours = [0, 1, 2.6, 4.2, 5, 6.1, 7, 8.6, 9, 10.7, 12, 13.7, 14.7, 16.4, 17.2, 18.1, 20, 21]
  const day = (h) => at(0, 0) - 86400000 + h * 3600000
  const dashPts = hours.map((h, i) => ({ ts: day(h), mem: [28, 29, 47, 40, 58, 71, 54, 38, 48, 56, 32, 32, 60, 47, 48, 47, 46, 38][i], cpu: [33, 53, 48, 30, 30, 32, 27, 14, 18, 30, 34, 26, 21, 64, 63, 61, 64, 46][i], disk: 41, diskActive: [33, 53, 47, 38, 40, 30, 22, 14, 22, 31, 27, 35, 56, 48, 47, 48, 45, 37][i], net: [8, 8, 16, 9, 15, 15, 18, 14, 14, 14, 18, 15, 16, 17, 34, 42, 20, 35][i] / 60 * 40 * M }))
  dashPts[4].net = 40 * M; dashPts[4].net = 15 / 60 * 40 * M; dashPts[15].net = 40 * M
  const sysPts = [41, 33, 29, 40, 58, 40, 24, 34, 27, 38, 59, 55, 49, 37, 44, 62, 64, 48, 41].map((c, i) => ({ ts: day(i * 1.166), cpu: c, mem: [14, 18, 10, 16, 24, 17, 10, 8, 13, 16, 27, 33, 27, 23, 25, 40, 37, 29, 25][i], disk: 41, diskActive: 10, net: 0 }))
  const ev = (id, ts, source, category, icon, title, detail = '', level = 'info') => ({ id, ts, source, category, level, icon, title, detail })
  const feed = [ev(95, at(11, 17), 'nexus', 'system', 'gear', 'System check completed', 'CPU 12% | Memory 34% | Disk 41%'), ev(94, at(11, 12), 'nexus', 'info', 'chat', 'New conversation started', 'Project Planning'), ev(93, at(11, 8), 'nexus', 'ai', 'brain', 'AI response received', 'Code Review'), ev(92, at(10, 56), 'system', 'info', 'battery', 'System information updated', 'Battery 82% (Charging)'), ev(91, at(10, 52), 'user', 'command', 'terminal', 'User command executed', 'help')]
  // charts end at 9 PM in the designs, although their clock shows the morning
  recent.forEach((r) => { r.ts += day(21) - NOW })
  const stream = [ev(77, at(11, 18, 21), 'nexus', 'system', 'target', 'System check completed successfully.', 'All systems operational. Ready for your next command.'), ev(76, at(11, 17, 42), 'monitor', 'monitor', 'gear', 'CPU usage: 12% | Memory: 34% | Disk: 41%', 'System resources are within normal limits.'), ev(75, at(11, 16, 37), 'user', 'command', 'chat', 'Message sent', 'Can you help me plan a Python project for a personal finance tracker?'), ev(74, at(11, 16, 34), 'nexus', 'ai', 'brain', 'Project planning initiated...', 'Analyzing requirements and generating project structure.'), ev(73, at(11, 14, 5), 'system', 'info', 'check', 'Updated conversation context.', 'Context saved successfully.'), ev(72, at(11, 12, 31), 'user', 'command', 'document', 'Message sent', 'Show me system status'), ev(71, at(11, 11, 3), 'nexus', 'system', 'gear', 'System information retrieved.', 'Hardware and network details updated.')]
  const sysLogs = [[11, 17, 42, 'System monitor initialized'], [11, 17, 40, 'Battery status: Charging (82%)'], [11, 17, 35, 'Network connected (192.168.1.42)'], [11, 17, 28, 'All systems operational'], [11, 17, 21, 'NEXUS monitoring active']]
  const actLogs = [[11, 18, 21, 'System monitor active'], [11, 17, 58, 'AI service ready'], [11, 16, 30, 'Context loaded (5 messages)'], [11, 14, 2, 'Conversation saved'], [11, 12, 17, 'User input received'], [11, 9, 43, 'System resources stable']]
  const logs = (opts.screen === 'activity' ? actLogs : sysLogs).map((l, i) => ev(60 - i, at(l[0], l[1], l[2]), 'system', 'info', '', l[3]))
  const conv = (id, title, ts) => ({ id, title, folder: '', pinned: false, provider: 'ollama', model: 'gemma3:4b', parentId: null, createdAt: ts, updatedAt: ts, messages: 3 })
  let conversations = [conv(5, 'System Check', at(11, 12)), conv(4, 'Project Planning', at(10, 42)), conv(3, 'Code Review', at(9, 18)), conv(2, 'General Help', at(16, 33, 0, 1)), conv(1, 'Ideas & Notes', at(14, 17, 0, 1))]
  const msg = (id, role, content, ts, x = {}) => ({ id, conversationId: 5, role, content, reasoning: '', status: 'ok', error: null, provider: 'ollama', model: 'gemma3:4b', tokensIn: 20, tokensOut: 90, latencyMs: 1200, firstTokenMs: 200, attachments: [], tools: [], createdAt: ts, ...x })
  const plan = "Absolutely! A Python personal finance tracker is a great project. Here's a structured plan to get you started:\n\n### Project Overview\n\nA command-line or desktop application to track income, expenses, and savings with data persistence, useful visualizations, and simple category management.\n\n#### Key Features\n\n- [x] Add, edit and delete transactions\n- [x] Categorize expenses and income\n- [x] View monthly summaries and charts\n- [x] Store data locally (SQLite or JSON)\n\n#### Suggested structure\n\n```python\nclass Transaction:\n    amount: float\n    category: str\n```\n\n| Module | Purpose |\n|---|---|\n| `models.py` | Data classes |\n| `storage.py` | SQLite access |"
  let messages = [msg(11, 'user', 'Can you help me plan a Python project for a personal finance tracker?', at(11, 15)), msg(12, 'assistant', plan, at(11, 16))]
  const task = (id, title, h, m, status = 'completed') => ({ id, title, detail: '', status, source: 'user', dueAt: null, createdAt: at(h, m), finishedAt: status === 'completed' ? at(h, m) : null })
  const tasks = [task(4, 'Project Planning', 11, 12), task(3, 'Code Review', 10, 42), task(2, 'General Help', 9, 18), task(1, 'System Check', 4, 33)]
  const d = (c) => ({ conversations: c, messages: c * 4, avgMs: 1200 + c * 100, success: 98 + c / 2 })
  const caps = (x = {}) => ({ streaming: true, vision: true, tools: false, reasoning: false, structured: true, sampling: true, context: 131072, maxOutput: null, inferred: false, ...x })
  const model = (id, size, x = {}) => ({ id, name: id, size, params: '4.3B', quant: 'Q4_K_M', family: 'gemma3', loaded: id === 'gemma3:4b', local: true, caps: caps(x) })
  const models = [model('gemma3:4b', 3350272259), model('qwen3.5:4b', 3324173757, { tools: true, reasoning: true })]
  const hardware = { os: 'Windows 11 Pro', osBuild: '26100', cpu: 'Intel i7-12700H', arch: 'x86_64', cores: 4, threads: 8, ramTotal: 8 * G, ramAvailable: 5 * G, ramType: 'DDR5', gpus: [{ name: 'Intel Iris Xe Graphics', vram: 134217728, shared: 4 * G }], storageTotal: 128 * G, storageFree: 75.7 * G, storageType: 'SSD', hostname: 'NEXUS-PC', ip: '192.168.1.42' }
  if (opts.empty) { conversations = []; messages = []; tasks.length = 0; feed.length = 0; stream.length = 0; logs.length = 0 }
  const calls = (window.__calls = [])
  const listeners = {}
  let cb = 0
  const rec = (id, name, tier, size, x = {}) => ({ id, name, maker: 'Google', params: '4B', size, memory: size * 1.12 + 9e8, vision: true, tools: true, license: 'Apache 2.0', note: 'Efficient newer Gemma with images and tools.', tier, fit: 'good', placement: 'Runs on the processor', tokensPerSecond: 6, recommended: true, ...x })
  const api = {
    settings_get: () => settings, settings_set: ({ patch }) => { Object.assign(settings, patch); fire('settings', { ...settings }); return { ...settings } }, app_info: () => ({ version: opts.version ?? '0.1.0', repo: 'https://github.com/emmynshuti1/NEXUS' }),
    metrics_now: () => recent, metrics_history: () => (opts.screen === 'system' ? sysPts : dashPts), hardware_info: () => hardware,
    activity_list: ({ query: q }) => (q.beforeId ? [] : q.limit === 100 ? ('text' in q ? stream.filter((e) => (!q.category || e.category === q.category) && (!q.text || `${e.title} ${e.detail}`.toLowerCase().includes(q.text.toLowerCase()))) : feed) : q.text ? feed.filter((e) => e.title.toLowerCase().includes(q.text.toLowerCase())) : logs),
    conversations_list: ({ search: s }) => (s ? conversations.filter((c) => c.title.toLowerCase().includes(s.toLowerCase())) : conversations), conversation_delete: ({ id }) => { conversations = conversations.filter((c) => c.id !== id); fire('changed', 'conversations') },
    conversation_update: ({ id, patch }) => { conversations = conversations.map((c) => (c.id === id ? { ...c, ...patch } : c)); fire('changed', 'conversations') }, conversation_clear: () => { messages = [] },
    messages_list: ({ conversation }) => (conversation === 5 ? messages : []), tasks_list: () => tasks, reminders_list: () => [],
    ai_status: () => (opts.noModel ? { state: 'none' } : { state: 'online', provider: 'ollama', providerName: 'Ollama', kind: 'ollama', model: 'gemma3:4b', local: true, caps: caps(), contextTokens: 8192 }),
    chat_stats: () => ({ conversations: 12, messages: 48, responses: 24, avgResponseMs: 1200, successRate: 100, tokensOut: 2000, tokensPerSecond: 22, uptime: 99.8, trend: [d(1), d(3), d(1), d(2)], uptimeTrend: [98.5, 99.4, 98.5, 99.8, 99.8, 98, 98, 99.6, 98.6, 99.6] }),
    providers_list: () => [{ id: 'ollama', kind: 'ollama', name: 'Ollama', baseUrl: 'http://127.0.0.1:11434', local: true, needsKey: false, key: null }, { id: 'openai', kind: 'openai', name: 'OpenAI', baseUrl: 'https://api.openai.com/v1', local: false, needsKey: true, key: null }],
    provider_kinds: () => ['ollama', 'lmstudio', 'openai', 'anthropic', 'gemini', 'compatible'].map((k) => ({ kind: k, name: { ollama: 'Ollama', lmstudio: 'LM Studio', openai: 'OpenAI', anthropic: 'Anthropic Claude', gemini: 'Google Gemini', compatible: 'OpenAI-compatible' }[k], baseUrl: 'http://127.0.0.1:1' })), provider_models: () => models,
    local_discover: () => ({ runtimes: [{ kind: 'ollama', name: 'Ollama', installed: true, running: true, version: '0.40.25', baseUrl: 'http://127.0.0.1:11434', models }, { kind: 'lmstudio', name: 'LM Studio', installed: false, running: false, version: null, baseUrl: 'http://127.0.0.1:1234', models: [] }], files: [] }),
    local_recommend: () => ({ hardware, models: [rec('llama3.2:3b', 'Llama 3.2 3B', 'lightweight', 2019392628, { maker: 'Meta', license: 'Llama 3.2 Community License' }), rec('gemma4:e2b', 'Gemma 4 E2B', 'balanced', 4587156264), rec('qwen3.5:9b', 'Qwen 3.5 9B', 'quality', 6550825373, { maker: 'Alibaba', fit: 'slow' })] }),
    tools_list: () => [{ name: 'get_system_status', title: 'Read system status', description: 'Current readings of this computer.', risk: 'read', permission: 'allow' }, { name: 'open_application', title: 'Open an application', description: 'Opens an installed application from the Start menu.', risk: 'act', permission: 'ask' }, { name: 'delete_file', title: 'Delete a file', description: 'Moves a file to the Recycle Bin.', risk: 'danger', permission: 'ask' }],
    voice_status: () => ({ engine: false, models: [], downloadSize: 68876053, ready: false }), folders_list: () => [], items_list: () => [], workflows_list: () => [], apps_list: () => ['Calculator', 'Notepad'], knowledge_search: () => [],
    processes: () => [{ name: 'msedge.exe', count: 12, cpu: 3.2, mem: 912 * M }, { name: 'explorer.exe', count: 1, cpu: 0.4, mem: 180 * M }], volumes: () => [{ name: 'Windows', mount: 'C:\\', fs: 'NTFS', kind: 'SSD', used: 52.3 * G, total: 128 * G, removable: false }],
    updates_check: () => ({ current: '0.1.0', available: null, releases: [] }),
    chat_send: ({ args }) => {
      const id = args.conversationId ?? 5, u = msg(100 + calls.length, 'user', args.text, NOW), a = msg(500 + calls.length, 'assistant', '', NOW, { status: 'streaming' })
      messages = [...messages, u, a]
      setTimeout(() => { fire('chat', { type: 'start', conversationId: id, user: u, assistant: a }); fire('chat', { type: 'delta', conversationId: id, id: a.id, text: 'Fixture ', reasoning: '' }) }, 5)
      window.__finish = () => fire('chat', { type: 'done', conversationId: id, message: { ...a, content: 'Fixture reply', status: 'ok' } })
      return { conversationId: id }
    },
  }
  const fire = (event, payload) => (listeners[event] ?? []).forEach((id) => window[`_${id}`]?.({ event, id, payload }))
  window.__fire = fire
  if (!opts.bridge) window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }
  // Inside the desktop application the bridge is locked, so capture.mjs answers its requests from this object instead.
  window[opts.bridge ?? '__TAURI_INTERNALS__'] = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback: (f) => { const id = ++cb; window[`_${id}`] = f; return id },
    unregisterCallback: () => {}, convertFileSrc: (p) => p,
    invoke: async (cmd, args) => {
      if (cmd === 'plugin:event|listen') { (listeners[args.event] ??= []).push(args.handler); return args.handler }
      if (cmd.startsWith('plugin:')) return false
      calls.push([cmd, args])
      return structuredClone(api[cmd]?.(args ?? {}) ?? null)
    },
  }
}
