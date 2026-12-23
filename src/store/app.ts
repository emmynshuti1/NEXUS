import { create } from 'zustand'
import { setHour12 } from '../lib/format'
import { applyFrames } from '../lib/frames'
import { setLanguage, t } from '../lib/i18n'
import { call, on, toError } from '../lib/ipc'
import type { ActivityEvent, AiStatus, Approval, Attachment, Conversation, InstallProgress, Message, Reminder, Screen, Settings, Snapshot, Stats, Task, ToolRecord } from '../lib/types'

export type Modal =
  | { kind: 'info' } | { kind: 'battery' } | { kind: 'network' } | { kind: 'processes' } | { kind: 'disks' } | { kind: 'temperature' }
  | { kind: 'calendar' } | { kind: 'task' } | { kind: 'workspace'; tab: string } | { kind: 'updates' } | { kind: 'clearData' } | { kind: 'help' }
  | { kind: 'palette' } | { kind: 'logs' } | { kind: 'event'; event: ActivityEvent } | { kind: 'conversations' } | { kind: 'compare' } | { kind: 'licenses' }
  | { kind: 'confirm'; title: string; body: string; action: string; danger?: boolean; run: () => void | Promise<void> }
  | { kind: 'prompt'; title: string; label: string; value: string; action: string; run: (v: string) => void | Promise<void> }
export interface Toast { id: number; text: string; tone: 'info' | 'ok' | 'error' }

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
}
interface Actions {
  boot(fresh?: boolean): Promise<void>
  go(s: Screen, tab?: string): void
  open(m: Modal): void
  close(): void
  toast(text: string, tone?: Toast['tone']): void
  fail(e: unknown): void
  save(patch: Partial<Settings>): Promise<void>
  loadConversations(): Promise<void>
  select(id: number | null): Promise<void>
  loadOlder(): Promise<void>
  send(text: string): Promise<boolean>
  refreshAi(): Promise<void>
  pick(provider: string, model: string): Promise<void>
  loadTasks(): Promise<void>
  set(p: Partial<State>): void
}
export type App = State & Actions

let toastId = 0
let listening = false

function applyAppearance(s: Settings) {
  setLanguage(s.language)
  setHour12(s.hour12)
  const r = document.documentElement
  const still = s.reducedMotion === 'on' || !s.animations || (s.reducedMotion === 'system' && matchMedia('(prefers-reduced-motion: reduce)').matches)
  r.dataset.motion = still ? 'off' : 'on'
  r.dataset.contrast = s.highContrast ? 'high' : 'normal'
  r.style.setProperty('--glow', String(s.glow))
  r.style.setProperty('--text-scale', String(s.textScale))
  applyFrames(s.glow, s.highContrast)
}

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

  set: (p) => set(p),
  async boot(fresh) {
    const [settings, info] = await Promise.all([call<Settings>('settings_get'), call<{ version: string; repo: string }>('app_info')])
    applyAppearance(settings)
    set({ settings, version: info.version, repo: info.repo, screen: settings.startScreen })
    if (!listening) {
      listening = true
      subscribe(set, get)
    }
    const [recent, events] = await Promise.all([call<Snapshot[]>('metrics_now'), call<ActivityEvent[]>('activity_list', { query: { limit: 100 } })])
    set({ recent, snap: recent.at(-1) ?? null, events, ready: true })
    await Promise.all([get().loadConversations(), get().refreshAi(), get().loadTasks()])
    const first = get().conversations[0]
    if (first && !fresh) await get().select(first.id)
  },
  go(screen, tab) {
    set({ screen, modals: [], ...(tab ? { settingsTab: tab } : {}), ...(screen === 'activity' ? { unseen: 0 } : {}) })
  },
  open: (m) => set({ modals: [...get().modals, m] }),
  close: () => set({ modals: get().modals.slice(0, -1) }),
  toast(text, tone = 'info') {
    const id = ++toastId
    set({ toasts: [...get().toasts.slice(-3), { id, text, tone }] })
    setTimeout(() => set({ toasts: get().toasts.filter((x) => x.id !== id) }), tone === 'error' ? 9000 : 4500)
  },
  fail(e) {
    const err = toError(e)
    if (err.code !== 'cancelled') get().toast(err.message, 'error')
  },
  async save(patch) {
    try {
      const settings = await call<Settings>('settings_set', { patch })
      applyAppearance(settings)
      set({ settings })
    } catch (e) {
      get().fail(e)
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
      set({ active: null, messages: [], hasMore: false, picked: null })
      return get().refreshAi()
    }
    set({ active: id, ...(id === get().active ? {} : { picked: null }) })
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
  async send(text) {
    const s = get()
    const files = s.attachments.filter((a) => a.id != null).map((a) => a.id)
    if (!text.trim() && !files.length) return false
    try {
      const r = await call<{ conversationId: number }>('chat_send', { args: { conversationId: s.active, text, attachments: files, provider: s.picked?.provider ?? null, model: s.picked?.model ?? null } })
      set({ attachments: [], draft: '' })
      if (s.active !== r.conversationId) await get().select(r.conversationId)
      return true
    } catch (e) {
      const err = toError(e)
      if (err.code === 'no_model') {
        get().toast(t('Set up an AI model to start chatting.'))
        get().go('settings', 'local')
      } else get().fail(err)
      return false
    }
  },
  async refreshAi() {
    const c = get().conversations.find((x) => x.id === get().active)
    const own = c?.provider && c.provider !== 'nexus' && c.model !== 'command' ? c : null
    const p = get().picked
    try {
      const ai = await call<AiStatus>('ai_status', { provider: p?.provider ?? own?.provider ?? null, model: p?.model ?? own?.model ?? null })
      set({ ai, stats: await call<Stats>('chat_stats', { provider: ai.provider ?? null }) })
    } catch (e) {
      get().fail(e)
    }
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
}))

type ChatEvent =
  | { type: 'start'; conversationId: number; user: Message | null; assistant: Message }
  | { type: 'delta'; conversationId: number; id: number; text: string; reasoning: string }
  | { type: 'tools'; conversationId: number; id: number; tools: ToolRecord[] }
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
    case 'truncate':
      return messages.filter((m) => m.id < e.from)
    case 'done':
      return messages.map((m) => (m.id === e.message.id ? e.message : m))
  }
}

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
  on<Settings>('settings', (settings) => {
    applyAppearance(settings)
    set({ settings })
    void get().refreshAi()
  })
  on<ChatEvent>('chat', (e) => {
    const busy = new Set(get().busy)
    if (e.type === 'start' && e.assistant.status === 'streaming') busy.add(e.conversationId)
    if (e.type === 'done') busy.delete(e.conversationId)
    set(e.conversationId === get().active ? { messages: applyChat(get().messages, e), busy } : { busy })
    if (e.type === 'done') {
      void get().refreshAi()
      if (e.message.status === 'ok') window.dispatchEvent(new CustomEvent('nexus-reply', { detail: e.message }))
    }
  })
  on<Approval>('approval', (a) => set({ approvals: [...get().approvals, a] }))
  on<number>('approval-closed', (id) => set({ approvals: get().approvals.filter((a) => a.id !== id) }))
  on<InstallProgress>('install', (p) => {
    const installs = { ...get().installs }
    if (p.phase === 'done' || p.phase === 'ended') {
      delete installs[p.model]
      window.dispatchEvent(new CustomEvent('nexus-install', { detail: p }))
    } else installs[p.model] = p
    set({ installs })
  })
  on<Reminder>('reminder', (r) => get().toast(`${t('Reminder')}: ${r.text}`))
  on<Attachment[]>('dropped', (list) => {
    list.filter((a) => a.error).forEach((a) => get().toast(a.error!, 'error'))
    const ok = list.filter((a) => !a.error)
    if (ok.length) {
      set({ attachments: [...get().attachments, ...ok].slice(0, 10) })
      if (get().screen !== 'assistant' && get().screen !== 'dashboard') get().go('assistant')
    }
  })
  on<string>('navigate', (to) => {
    if (to === 'new') {
      void get().select(null)
      get().go('assistant')
    } else if (to === 'calendar') get().open({ kind: 'calendar' })
  })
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
