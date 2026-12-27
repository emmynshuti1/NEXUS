export type Screen = 'dashboard' | 'assistant' | 'system' | 'activity' | 'settings'
export interface Settings {
  language: string; userName: string; startScreen: Screen; autostart: boolean; startMinimized: boolean; closeToTray: boolean; hour12: boolean
  notifications: boolean; notifyReplies: boolean; firstRunDone: boolean; seenVersion: string; splash: boolean; sounds: boolean; weatherPlace: string; quickCommands: string[]; cards: Record<string, string>; layout: unknown; tooltips: 'full' | 'short' | 'off'
  uiScale: number; textScale: number; iconScale: number; glow: number; globeQuality: 'high' | 'balanced' | 'static' | 'off'; animations: boolean
  reducedMotion: 'system' | 'on' | 'off'; highContrast: boolean; hardwareAcceleration: boolean
  theme: 'dark' | 'midnight' | 'light' | 'system'; accent: string; accentHue: number; font: 'nexus' | 'system' | 'readable' | 'dyslexic'; colorVision: 'normal' | 'redgreen' | 'blueyellow' | 'mono'
  messageWidth: 'normal' | 'wide' | 'full'; lineSpacing: number; strongFocus: boolean; underlineLinks: boolean; largeTargets: boolean; solidPanels: boolean; announceReplies: boolean; visualAlerts: boolean; suggestions: boolean
  defaultProvider: string | null; defaultModel: string | null; temperature: number | null; topP: number | null; maxTokens: number; contextTokens: number
  effort: 'default' | 'low' | 'medium' | 'high'; persona: string; assistantName: string; tone: string; memoryEnabled: boolean; toolsEnabled: boolean; knowledgeEnabled: boolean
  toolPermissions: Record<string, Permission>
  autoStartRuntime: boolean; keepAlive: string; gpuLayers: number | null; modelDirs: string[]
  micId: string; sttEngine: string; sttModel: 'tiny' | 'base' | 'small'; sttLanguage: string; autoSend: boolean; dictationClean: boolean; speakReplies: boolean; writeWithVoice: boolean; ttsEngine: string; talkListens: boolean; ownWords: string; folderNotes: Record<string, string>; cloudVoices: Record<string, string>; naturalVoices: Record<string, string>; ttsVoice: string; ttsRate: number
  voiceMode: 'toggle' | 'hold'; voiceActivation: boolean; railHover: boolean; autoSwitch: boolean
  localOnly: boolean; saveConversations: boolean; retentionDays: number; diagnostics: boolean
  pollMs: number; historyDays: number; tempUnit: 'C' | 'F'; alerts: boolean; cpuAlert: number; memAlert: number; diskAlert: number; batteryAlert: number
  updateCheck: boolean; updatePrereleases: boolean; updateMode: 'auto' | 'download' | 'notify'; backgroundShortcuts: boolean; shortcuts: Record<string, string>
}
export type Permission = 'allow' | 'ask' | 'deny'
export interface Battery { percent: number; charging: boolean; plugged: boolean; secondsLeft: number | null }
export interface Snapshot {
  ts: number; cpu: number; cpuMhz: number | null; mem: number; memUsed: number; memTotal: number; disk: number; diskUsed: number; diskTotal: number
  diskActive: number | null; netDown: number; netUp: number; battery: Battery | null; gpu: number | null; temp: number | null; uptime: number
}
export interface Point { ts: number; cpu: number; mem: number; disk: number; diskActive: number | null; net: number }
export interface Hardware {
  os: string; osBuild: string; cpu: string; arch: string; cores: number; threads: number; ramTotal: number; ramAvailable: number; ramType: string | null
  gpus: { name: string; vram: number; shared: number }[]; storageTotal: number; storageFree: number; storageType: string | null; hostname: string; ip: string | null
}
export interface ActivityEvent { id: number; ts: number; source: string; category: string; level: string; icon: string; title: string; detail: string }
export interface Conversation {
  id: number; title: string; folder: string; pinned: boolean; provider: string | null; model: string | null; parentId: number | null
  createdAt: number; updatedAt: number; messages: number; temporary?: boolean
}
export interface Attachment { id?: number; name: string; kind: string; size: number; truncated?: boolean; error?: string; image?: { mime: string; data: string } }
export interface ToolRecord { id: string; name: string; title: string; detail: string; status: 'running' | 'waiting' | 'ok' | 'error' | 'denied'; result: string }
export interface Message {
  id: number; conversationId: number; role: 'user' | 'assistant'; content: string; reasoning: string; status: 'ok' | 'streaming' | 'error' | 'cancelled'
  error: string | null; provider: string | null; model: string | null; tokensIn: number | null; tokensOut: number | null; latencyMs: number | null
  firstTokenMs: number | null; attachments: Attachment[]; tools: ToolRecord[]; createdAt: number; starred?: boolean
}
export interface Day { conversations: number; messages: number; avgMs: number | null; success: number | null }
export interface Stats {
  conversations: number; messages: number; responses: number; avgResponseMs: number | null; successRate: number | null; tokensOut: number
  tokensPerSecond: number | null; uptime: number | null; trend: Day[]; uptimeTrend: (number | null)[]
}
export interface Caps {
  streaming: boolean; vision: boolean; tools: boolean; reasoning: boolean; structured: boolean; sampling: boolean
  context: number | null; maxOutput: number | null; inferred: boolean
}
export interface ModelInfo {
  id: string; name: string; size: number | null; params: string | null; quant: string | null; family: string | null; loaded: boolean; local: boolean; caps: Caps
}
export interface Provider { id: string; kind: string; name: string; baseUrl: string; local: boolean; needsKey: boolean; key: string | null }
export interface AiStatus {
  state: 'none' | 'online' | 'busy' | 'offline' | 'unknown' | 'blocked'; reason?: string | null; checkedAt?: number | null; provider?: string; providerName?: string; kind?: string; model?: string; local?: boolean
  caps?: Caps | null; contextTokens?: number
  /** Another model that answers while the chosen one cannot. */
  standIn?: { model: string; provider: string; local: boolean } | null
}
export type TaskStatus = 'pending' | 'running' | 'completed' | 'failed' | 'cancelled'
export interface Task { id: number; title: string; detail: string; status: TaskStatus; source: string; dueAt: number | null; createdAt: number; finishedAt: number | null }
export interface Reminder { id: number; text: string; dueAt: number; repeat: string; done: boolean }
export interface Item { id: number; title: string; body: string; updatedAt: number }
export type Step =
  | { type: 'systemCheck' } | { type: 'openApp'; value: string } | { type: 'openUrl'; value: string } | { type: 'notify'; value: string }
  | { type: 'note'; value: string } | { type: 'task'; value: string } | { type: 'wait'; seconds: number } | { type: 'ask'; value: string }
export interface Workflow { id: number; name: string; description: string; steps: Step[]; lastRun: number | null }
export interface Approval { id: number; conversationId: number; tool: string; title: string; risk: string; preview: string; reason: string; /** What can be allowed for the rest of the conversation: this action, or all steps in other programs. */ remember?: 'action' | 'group' | null }
export interface Runtime { kind: string; name: string; installed: boolean; running: boolean; version: string | null; baseUrl: string; models: ModelInfo[] }
export interface Discovery { runtimes: Runtime[]; files: { name: string; path: string; size: number }[] }
export interface Recommendation {
  id: string; name: string; maker: string; params: string; size: number; memory: number; vision: boolean; tools: boolean; license: string; note: string
  tier: 'lightweight' | 'balanced' | 'quality'; fit: 'great' | 'good' | 'slow' | 'no'; placement: string; tokensPerSecond: number; recommended: boolean
}
export interface Cal { id: number; name: string; hue: number; kind: 'own' | 'file' | 'web' | 'holidays'; host: string; visible: boolean; alert: number; syncedAt: number | null; error: string; events: number }
export interface CalEvent { id: number; calendar: number; calendarName: string; hue: number; title: string; place: string; note: string; url: string; start: number; end: number; allDay: boolean; rule: string; key: number; alarm: number | null; editable: boolean }
export interface CalFound { token: number; name: string; file: string; count: number; repeated: number; first: number | null; last: number | null; samples: string[] }
export interface PluginOption { id: string; label: string; help: string; placeholder: string; default: string; secret: boolean; optional: boolean }
export interface PluginAction { name: string; title: string; description: string; words: string; parameters: Record<string, { type?: string; description?: string; enum?: string[] }>; required: string[]; request: { method: string; url: string; query: Record<string, string>; headers: Record<string, string>; body: unknown } | null; open: string; result: { path: string; fields: string[]; limit: number }; writes: boolean }
export interface Manifest { id: string; name: string; description: string; version: string; author: string; homepage: string; icon: string; category: string; options: PluginOption[]; actions: PluginAction[]; commands: { key: string; title: string; prompt: string }[]; server: { url: string; headers: Record<string, string>; command: string; args: string[]; env: Record<string, string> } | null }
export interface Plugin extends Manifest { source: 'built-in' | 'file' | 'own' | 'server'; enabled: boolean; trusted: boolean; optionsSet: Record<string, string>; missing: string[]; tools: { name: string; title: string; description: string; risk: string }[]; error: string }
export interface EngineOffer { id: string; name: string; params: string; note: string; size: number; ready: boolean; recommended: boolean; fits: boolean }
export interface Setup { ready: boolean; model: string | null; service: string | null; local: boolean; internet: boolean; localOnly: boolean; offers: EngineOffer[]; wish: string | null; hears: boolean; hearsSize: number; speaks: boolean; diskFree: number }
export interface Choice { provider: string; service: string; model: string; local: boolean }
export interface InstallProgress { model: string; phase: string; done?: number; total?: number; speed?: number; eta?: number | null; error?: string | null }
export interface ToolInfo { name: string; title: string; description: string; risk: string; group: string; permission: Permission }
export interface Release { version: string; name: string; notes: string; date: string; url: string; prerelease: boolean; installable: boolean }
export interface Updates { current: string; available: Release | null; releases: Release[] }
export interface VoiceStatus { engine: boolean; models: string[]; downloadSize: number; ready: boolean }
export interface Folder { id: number; path: string; docs: number }
export interface Hit { path: string; name: string; snippet: string }
export interface Proc { name: string; count: number; cpu: number; mem: number }
export interface Volume { name: string; mount: string; fs: string; kind: string; used: number; total: number; removable: boolean }
export interface VoicePack { id: string; lang: string; name: string; size: number; ready: boolean; alone: boolean; licence: string }
export interface SpeechOptions { engines: { id: string; name: string; kind: string; local: boolean; voices: string[] }[]; hears: string | null; speaks: string | null; silent: string[] }
export interface Weather { place: string; temp: number; feels: number; humidity: number; wind: number; code: number; text: string; days: { date: string; min: number; max: number; rain: number | null; code: number; text: string }[] }
export interface Finding { id: string; level: 'serious' | 'advice'; title: string; value: string; action: string }
export interface Briefing { overdue: Task[]; today: Task[]; open: number; doneYesterday: number; reminders: Reminder[]; events: CalEvent[]; weather: Weather | null; findings: Finding[]; score: number }
export interface Insights { days: number[]; hours: number[]; models: [string, number][]; actions: [string, number][]; streak: number; words: number; tasksDone: number; focusMinutes: number; starred: number }
export interface Starred { id: number; conversationId: number; conversation: string; role: string; excerpt: string; createdAt: number }
