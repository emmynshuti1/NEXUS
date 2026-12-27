import { create } from 'zustand'
import { setHour12 } from '../lib/format'
import { fit } from '../lib/fit'
import { applyFrames } from '../lib/frames'
import { look, SIGNAL } from '../lib/theme'
import { cue } from '../lib/sound'
import { forget, knows, setLanguage, t, teach } from '../lib/i18n'
import { near, twelve } from '../lib/near'
import { call, on, toError } from '../lib/ipc'
import type { ActivityEvent, AiStatus, Approval, Attachment, CalFound, Conversation, InstallProgress, Message, Reminder, Screen, Settings, Snapshot, Stats, Task, ToolRecord } from '../lib/types'

export type Modal =
  | { kind: 'info' } | { kind: 'battery' } | { kind: 'network' } | { kind: 'processes' } | { kind: 'disks' } | { kind: 'temperature' }
  | { kind: 'calendar'; found?: CalFound[]; day?: number } | { kind: 'task' } | { kind: 'workspace'; tab: string } | { kind: 'updates' } | { kind: 'clearData' } | { kind: 'help' }
  | { kind: 'palette'; q?: string } | { kind: 'logs' } | { kind: 'event'; event: ActivityEvent } | { kind: 'conversations' } | { kind: 'compare' } | { kind: 'licenses' }
  | { kind: 'briefing' } | { kind: 'focus' } | { kind: 'insights' } | { kind: 'cheatSheet' } | { kind: 'health' } | { kind: 'news' } | { kind: 'quickCommands' } | { kind: 'cards'; screen?: Screen } | { kind: 'status' } | { kind: 'meeting' } | { kind: 'picture'; src: string } | { kind: 'preview'; list: { source: { id: number } | { message: number; index: number }; name: string }[]; index: number; page?: number }
  | { kind: 'confirm'; title: string; body: string; action: string; danger?: boolean; run: () => void | Promise<void> }
  | { kind: 'folder'; name: string } | { kind: 'setup' }
  | { kind: 'prompt'; title: string; label: string; value: string; action: string; run: (v: string) => void | Promise<void> }
export interface Toast { id: number; text: string; tone: 'info' | 'ok' | 'error'; action?: { label: string; run: () => void } }

interface State {
  ready: boolean
  settings: Settings
  version: string
  repo: string
  screen: Screen
  settingsTab: string
  modals: Modal[]
  toasts: Toast[]
  online: boolean
  visible: boolean
  snap: Snapshot | null
  recent: Snapshot[]
  events: ActivityEvent[]
  unseen: number
  conversations: Conversation[]
  active: number | null
  messages: Message[]
  hasMore: boolean
  busy: Set<number>
  stats: Stats | null
  ai: AiStatus
  tasks: Task[]
  reminders: Reminder[]
  approvals: Approval[]
  installs: Record<string, InstallProgress>
  attachments: Attachment[]
  draft: string
  /** Model chosen for the open conversation but not used in it yet. */
  picked: { provider: string; model: string } | null
  /** The user's picture as a data address. Shown wherever a person is shown. */
  avatar: string | null
  /** How far starting has come, for the opening screen. */
  stage: number
  installed: boolean
  /** The edition from the Microsoft Store, which gets new versions from there. */
  store: boolean
  updateReady: string | null
  updateAvailable: string | null
  focus: { until: number; minutes: number; label: string } | null
  /** The next new conversation is deleted when NEXUS closes. */
  secret: boolean
  /** The folder in which the next new conversation begins. */ folder: string
  /** Text searched inside the open conversation, or null while the search bar is closed. */
  find: string | null
  rail: boolean
  /** Name of a recording whose speech is being written down. */
  reading: string | null
  tour: boolean
  zoomAt: number
  /** Grows when the language changes, so that every text is written anew. */
  tongue: number
}
interface Actions {
  boot(fresh?: boolean): Promise<void>
  go(s: Screen, tab?: string): void
  open(m: Modal): void
  close(): void
  toast(text: string, tone?: Toast['tone'], action?: Toast['action']): void
  fail(e: unknown): void
  save(patch: Partial<Settings>): Promise<void>
  loadConversations(): Promise<void>
  select(id: number | null): Promise<void>
  loadOlder(): Promise<void>
  /** `spoken`: the question was said aloud, and the answer will be heard. */ send(text: string, spoken?: boolean): Promise<boolean>
  refreshAi(): Promise<void>
  /** Contacts the provider now and shows the result. */
  checkAi(): Promise<void>
  pick(provider: string, model: string): Promise<void>
  loadTasks(): Promise<void>
  /** Reads the texts of the language again after they have changed. */
  relearn(): Promise<void>
  set(p: Partial<State>): void
  zoom(to: number): void
}
export type App = State & Actions

let toastId = 0
let zoomSave = 0
let recheck = 0
/** A quick reply can be complete before the new conversation is open. It waits here until it is. */
let sending = 0, saving = 0
let early: Message | null = null
const replied = (m: Message) => window.dispatchEvent(new CustomEvent('nexus-reply', { detail: m }))
let listening = false

const systemDark = () => matchMedia('(prefers-color-scheme: dark)').matches
function applyAppearance(s: Settings) {
  setLanguage(s.language)
  setHour12(s.hour12)
  const r = document.documentElement, d = r.dataset
  const still = s.reducedMotion === 'on' || !s.animations || (s.reducedMotion === 'system' && matchMedia('(prefers-reduced-motion: reduce)').matches)
  const k = look(s.theme, s.accent, s.accentHue, systemDark())
  const glow = k.light ? s.glow * 0.25 : s.glow
  const vars = { '--hue': String(k.hue), '--spin': String(k.spin), '--lb': String(k.lb), '--lk': String(k.lk), '--sb': String(SIGNAL[k.light ? 'light' : 'dark'][0]), '--sk': String(SIGNAL[k.light ? 'light' : 'dark'][1]), '--glow': String(glow), '--text-scale': String(s.textScale), '--icon-scale': String(s.iconScale ?? 1), '--lines': String(s.lineSpacing) }
  for (const [n, v] of Object.entries(vars)) r.style.setProperty(n, v)
  d.motion = still ? 'off' : 'on'
  d.contrast = s.highContrast ? 'high' : 'normal'
  d.theme = k.light ? 'light' : 'dark'
  d.font = s.font
  d.vision = s.colorVision
  d.width = s.messageWidth
  if ((s.iconScale ?? 1) !== 1) d.icons = 'own'
  else delete d.icons
  d.assist = [s.strongFocus && 'focus', s.underlineLinks && 'links', s.largeTargets && 'targets', s.solidPanels && 'solid'].filter(Boolean).join(' ')
  fit({ text: s.textScale, icon: s.iconScale ?? 1, font: s.font })
  applyFrames(glow, s.highContrast, k)
  // The next start can show the right colours before the settings have been read.
  try { localStorage.setItem('nexus-look', JSON.stringify({ vars, theme: d.theme, motion: d.motion, font: s.font, splash: s.splash, lang: s.language })) } catch { /* private storage may be off */ }
}
/** Fetches the texts of a language once. Without them everything stays in English, which still works. */
async function learn(code: string) {
  if (knows(code)) return
  await call<string>('language_pack', { code }).then((x) => teach(code, x ?? '')).catch((e) => console.warn('language', e))
}
export const nameOf = (s: Settings) => s.userName?.trim() || t('YOU')
export const botName = (s: Settings) => s.assistantName?.trim() || 'NEXUS'

export const useApp = create<App>((set, get) => ({
  ready: false,
  settings: {} as Settings,
  version: '',
  repo: '',
  screen: 'dashboard',
  settingsTab: 'general',
  modals: [],
  toasts: [],
  online: navigator.onLine,
  visible: true,
  snap: null,
  recent: [],
  events: [],
  unseen: 0,
  conversations: [],
  active: null,
  messages: [],
  hasMore: false,
  busy: new Set(),
  stats: null,
  ai: { state: 'none' },
  tasks: [],
  reminders: [],
  approvals: [],
  installs: {},
  attachments: [],
  draft: '',
  picked: null,
  avatar: null,
  stage: 0,
  installed: false,
  store: false,
  updateReady: null,
  updateAvailable: null,
  focus: null,
  secret: false,
  folder: '',
  find: null,
  rail: localStorage.getItem('nexus-rail') === '1',
  reading: null,
  tour: false,
  zoomAt: 0,
  tongue: 0,

  set: (p) => set(p),
  async boot(fresh) {
    const [stored, info] = await Promise.all([call<Settings>('settings_get'), call<{ version: string; repo: string; installed: boolean; store?: boolean }>('app_info')])
    let settings = stored
    // The first start speaks the language of Windows. It can be changed on the first page.
    if (!settings.firstRunDone && settings.language === 'en' && !localStorage.getItem('nexus-spoken')) {
      localStorage.setItem('nexus-spoken', '1')
      const l = near()[0]
      // A language that is hardly translated yet would be a riddle. It can still be chosen.
      const done = l && l !== 'en' ? (await call<{ code: string; done: number }[]>('language_info').catch(() => []))?.find((x) => x.code === l)?.done ?? 0 : 0
      if (done >= 50) settings = await call<Settings>('settings_set', { patch: { language: l, hour12: twelve(l) } }).then((x) => x ?? settings).catch(() => settings)
    }
    await learn(settings.language)
    applyAppearance(settings)
    set({ settings, version: info.version, repo: info.repo, installed: !!info.installed, store: !!info.store, screen: settings.startScreen, stage: 1 })
    void call<string | null>('avatar_get').then((avatar) => set({ avatar })).catch(() => {})
    void call<string | null>('update_ready').then((updateReady) => set({ updateReady })).catch(() => {})
    if (!listening) {
      listening = true
      subscribe(set, get)
    }
    const [recent, events] = await Promise.all([call<Snapshot[]>('metrics_now'), call<ActivityEvent[]>('activity_list', { query: { limit: 100 } })])
    set({ recent, snap: recent.at(-1) ?? null, events, ready: true, stage: 2 })
    await Promise.all([get().loadConversations(), get().refreshAi(), get().loadTasks()])
    const first = get().conversations[0]
    if (first && !fresh) await get().select(first.id)
    set({ stage: 3 })
  },
  go(screen, tab) {
    set({ screen, modals: [], ...(tab ? { settingsTab: tab } : {}), ...(screen === 'activity' ? { unseen: 0 } : {}) })
  },
  open: (m) => set({ modals: [...get().modals, m] }),
  close: () => set({ modals: get().modals.slice(0, -1) }),
  toast(text, tone = 'info', action) {
    const id = ++toastId
    set({ toasts: [...get().toasts.slice(-3), { id, text, tone, action }] })
    setTimeout(() => set({ toasts: get().toasts.filter((x) => x.id !== id) }), tone === 'error' ? 9000 : action ? 8000 : 4500)
  },
  fail(e) {
    const err = toError(e)
    cue('error')
    if (err.code !== 'cancelled') get().toast(err.message, 'error')
  },
  async relearn() {
    const { language } = get().settings
    forget(language)
    await learn(language)
    setLanguage(language)
    set({ tongue: get().tongue + 1 })
  },
  async save(patch) {
    saving++
    try {
      const settings = await call<Settings>('settings_set', { patch })
      await learn(settings.language)
      // While a later change is on its way, an earlier answer would show the old state for a moment.
      if (saving === 1) { const other = settings.language !== get().settings.language; applyAppearance(settings); set({ settings, ...(other ? { tongue: get().tongue + 1 } : {}) }) }
    } catch (e) {
      get().fail(e)
    } finally {
      saving--
    }
  },
  async loadConversations() {
    const conversations = await call<Conversation[]>('conversations_list', { search: null })
    set({ conversations })
    const a = get().active
    if (a != null && !conversations.some((c) => c.id === a)) set({ active: null, messages: [], hasMore: false })
  },
  async select(id) {
    if (id == null) {
      set({ active: null, messages: [], hasMore: false, picked: null, find: null, secret: false, folder: '' })
      return get().refreshAi()
    }
    set({ active: id, ...(id === get().active ? {} : { picked: null, find: null, secret: false }) })
    const m = await call<Message[]>('messages_list', { conversation: id, before: null, limit: 60 })
    if (get().active === id) set({ messages: m, hasMore: m.length === 60 })
    void get().refreshAi()
  },
  async loadOlder() {
    const { active, messages } = get()
    if (active == null || !messages.length) return
    const m = await call<Message[]>('messages_list', { conversation: active, before: messages[0].id, limit: 60 })
    if (get().active === active) set({ messages: [...m, ...get().messages], hasMore: m.length === 60 })
  },
  async send(text, spoken = false) {
    const s = get()
    const files = s.attachments.filter((a) => a.id != null).map((a) => a.id)
    if (!text.trim() && !files.length) return false
    sending++
    try {
      const r = await call<{ conversationId: number }>('chat_send', { args: { conversationId: s.active, text, attachments: files, provider: s.picked?.provider ?? null, model: s.picked?.model ?? null, spoken, folder: s.active == null && !s.secret && s.folder ? s.folder : null, private: s.secret && s.active == null } })
      cue('send')
      set({ attachments: [], draft: '' })
      if (s.active !== r.conversationId) await get().select(r.conversationId)
      if (early?.conversationId === r.conversationId) replied(early)
      return true
    } catch (e) {
      const err = toError(e)
      if (err.code === 'no_model') {
        // The question stays in the field and can be sent from there as soon as a model is ready.
        get().open({ kind: 'setup' })
      } else get().fail(err)
      return false
    } finally {
      sending--
      early = null
    }
  },
  async refreshAi() {
    const c = get().conversations.find((x) => x.id === get().active)
    const own = c?.provider && c.provider !== 'nexus' && c.model !== 'command' ? c : null
    const p = get().picked
    try {
      clearTimeout(recheck)
      const ai = await call<AiStatus>('ai_status', { provider: p?.provider ?? own?.provider ?? null, model: p?.model ?? own?.model ?? null })
      set({ ai, stats: await call<Stats>('chat_stats', { provider: ai.provider ?? null }) })
      // A busy provider is asked again after a while, so that the display does not keep an old problem.
      if (ai.state === 'busy') recheck = window.setTimeout(() => void get().checkAi(), 30_000)
    } catch (e) {
      get().fail(e)
    }
  },
  async checkAi() {
    const { provider } = get().ai
    if (provider) await call('provider_models', { id: provider }).catch(() => {})
    await get().refreshAi()
  },
  async pick(provider, model) {
    set({ picked: { provider, model } })
    await get().save({ defaultProvider: provider, defaultModel: model })
    await get().refreshAi()
  },
  async loadTasks() {
    const [tasks, reminders] = await Promise.all([call<Task[]>('tasks_list', { from: null, to: null }), call<Reminder[]>('reminders_list')])
    set({ tasks, reminders })
  },
  zoom(to) {
    const uiScale = Math.round(Math.min(3, Math.max(0.5, to)) * 20) / 20
    set({ settings: { ...get().settings, uiScale }, zoomAt: Date.now() })
    clearTimeout(zoomSave)
    zoomSave = window.setTimeout(() => void get().save({ uiScale }), 500)
  },
}))

export type ChatEvent =
  | { type: 'start'; conversationId: number; user: Message | null; assistant: Message }
  | { type: 'delta'; conversationId: number; id: number; text: string; reasoning: string }
  | { type: 'tools'; conversationId: number; id: number; tools: ToolRecord[] }
  | { type: 'reset'; conversationId: number; id: number }
  | { type: 'truncate'; conversationId: number; from: number }
  | { type: 'done'; conversationId: number; message: Message }

/** Pure so it can be tested: applies one chat event to the open conversation. */
export function applyChat(messages: Message[], e: ChatEvent): Message[] {
  switch (e.type) {
    case 'start': {
      const add = [e.user, e.assistant].filter((m): m is Message => !!m && !messages.some((x) => x.id === m.id))
      return add.length ? [...messages, ...add] : messages
    }
    case 'delta':
      return messages.map((m) => (m.id === e.id ? { ...m, content: m.content + e.text, reasoning: m.reasoning + e.reasoning } : m))
    case 'tools':
      return messages.map((m) => (m.id === e.id ? { ...m, tools: e.tools } : m))
    // Another model begins again. What the first one had written is not part of the reply.
    case 'reset':
      return messages.map((m) => (m.id === e.id ? { ...m, content: '', reasoning: '' } : m))
    case 'truncate':
      return messages.filter((m) => m.id < e.from)
    case 'done':
      return messages.map((m) => (m.id === e.message.id ? e.message : m))
  }
}

/** Adds files to the next message. Nobody should believe that a file was sent which was not. */
export function addFiles(list: Attachment[]) {
  const { attachments, set, toast } = useApp.getState(), all = [...attachments, ...list]
  set({ attachments: all.slice(0, 10) })
  for (const a of all.slice(10)) if (a.id != null) void call('attachment_drop', { id: a.id }).catch(() => {})
  if (all.length > 10) toast(t('A message can hold 10 files. {n} were left out.', { n: all.length - 10 }), 'error')
}
/** Views the assistant can open by name. */
const viewOf = (v: string): Modal => (['tasks', 'reminders', 'notes', 'prompts', 'workflows', 'documents', 'saved'].includes(v) ? { kind: 'workspace', tab: v } : ({ kind: v } as Modal))

function subscribe(set: (p: Partial<State>) => void, get: () => App) {
  on<Snapshot>('metrics', (s) => set({ snap: s, recent: [...get().recent.slice(-179), s] }))
  on<ActivityEvent>('activity', (e) => {
    const seen = get().screen === 'activity'
    set({ events: [e, ...get().events].slice(0, 200), unseen: seen || e.level === 'info' ? get().unseen : get().unseen + 1 })
  })
  on<boolean>('visible', (visible) => set({ visible }))
  on<boolean>('network', (online) => set({ online }))
  window.addEventListener('online', () => set({ online: true }))
  window.addEventListener('offline', () => set({ online: false }))
  on<Settings>('settings', async (settings) => {
    if (saving > 1 || document.documentElement.dataset.sizing) return
    if (!knows(settings.language)) await learn(settings.language)
    const other = settings.language !== get().settings.language
    applyAppearance(settings)
    set({ settings, ...(other ? { tongue: get().tongue + 1 } : {}) })
    void get().refreshAi()
  })
  on<ChatEvent>('chat', (e) => {
    window.dispatchEvent(new CustomEvent('nexus-chat', { detail: e }))
    const busy = new Set(get().busy)
    if (e.type === 'start' && e.assistant.status === 'streaming') busy.add(e.conversationId)
    if (e.type === 'done') busy.delete(e.conversationId)
    set(e.conversationId === get().active ? { messages: applyChat(get().messages, e), busy } : { busy })
    if (e.type === 'done') {
      void get().refreshAi()
      if (sending && e.conversationId !== get().active) early = e.message
      else replied(e.message)
    }
  })
  on<string | null>('reading', (reading) => set({ reading }))
  on<{ provider: string; model: string }>('model-chosen', (picked) => { set({ picked }); void get().refreshAi() })
  on<Approval>('approval', (a) => set({ approvals: [...get().approvals, a] }))
  on<number>('approval-closed', (id) => set({ approvals: get().approvals.filter((a) => a.id !== id) }))
  on<InstallProgress>('install', (p) => {
    const installs = { ...get().installs }
    if (p.phase === 'done' || p.phase === 'ended') {
      delete installs[p.model]
      window.dispatchEvent(new CustomEvent('nexus-install', { detail: p }))
      if (p.model === `language-${get().settings.language}`) void get().relearn()
    } else installs[p.model] = p
    set({ installs })
  })
  // Every window shows it, one of them plays the tone.
  on<Reminder>('reminder', (r) => { if (!new URLSearchParams(location.search).get('view')) cue('done'); get().toast(`${t('Reminder')}: ${r.text}`) })
  on<CalFound[] | { error: string }>('calendar-files', (f) => ('error' in f ? get().toast(f.error, 'error') : get().open({ kind: 'calendar', found: f })))
  on<Attachment[]>('dropped', (list) => {
    list.filter((a) => a.error).forEach((a) => get().toast(a.error!, 'error'))
    const ok = list.filter((a) => !a.error)
    if (ok.length) {
      addFiles(ok)
      if (get().screen !== 'assistant' && get().screen !== 'dashboard') get().go('assistant')
    }
  })
  on<string>('navigate', (to) => {
    if (to === 'new') {
      void get().select(null)
      get().go('assistant')
    } else if (to.startsWith('chat/')) {
      void get().select(+to.slice(5))
      get().go('assistant')
    } else if (to.startsWith('rail/')) {
      const rail = to === 'rail/narrow'
      localStorage.setItem('nexus-rail', rail ? '1' : '0')
      set({ rail })
    } else if (to.startsWith('arrange/')) window.dispatchEvent(new CustomEvent('nexus-arrange', { detail: to.slice(8) }))
    else if (to === 'calendar') get().open({ kind: 'calendar' })
    else if (to.startsWith('settings/')) get().go('settings', to.slice(9))
    else if (to.startsWith('view/')) get().open(viewOf(to.slice(5)))
    else if (['dashboard', 'assistant', 'system', 'activity', 'settings'].includes(to)) get().go(to as Screen)
  })
  on<string | null>('avatar', (avatar) => set({ avatar }))
  on<string>('update-ready', (updateReady) => set({ updateReady }))
  on<{ version: string }>('update-available', (u) => set({ updateAvailable: u.version }))
  on<State['focus']>('focus', (focus) => set({ focus }))
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => { if (get().settings.theme === 'system') applyAppearance(get().settings) })
  on<string>('changed', (what) => {
    if (what === 'conversations') void get().loadConversations()
    if (what === 'tasks' || what === 'reminders') void get().loadTasks()
    if (what === 'models' || what === 'health' || what === 'conversations') void get().refreshAi()
    if (what === 'activity') set({ events: [], unseen: 0 })
    window.dispatchEvent(new CustomEvent('nexus-changed', { detail: what }))
  })
}

/** Runs `load` now and again whenever the core reports a change of one of `kinds`. */
export function onChanged(kinds: string[], load: () => void) {
  const h = (e: Event) => kinds.includes((e as CustomEvent<string>).detail) && load()
  window.addEventListener('nexus-changed', h)
  return () => window.removeEventListener('nexus-changed', h)
}
