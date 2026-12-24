import { confirmClear, grabScreen, pickFiles } from '../components/Composer'
import type { Message } from './types'
import { botName, useApp, type Modal } from '../store/app'
import { t } from './i18n'
import { call } from './ipc'
import { speak, startTalk, stopSpeaking, toggleVoice, useVoiceState } from './voice'

const app = () => useApp.getState()
const open = (m: Modal) => () => app().open(m)
const lastReply = (): Message | undefined => app().messages.findLast((m) => m.role === 'assistant' && m.content)

export const focusComposer = () => setTimeout(() => document.getElementById('composer')?.focus(), 50)
export function newChat(secret = false) {
  void app().select(null).then(() => app().set({ secret }))
  app().go('assistant')
  focusComposer()
  if (secret) app().toast(t('Private conversation. It is deleted when NEXUS closes.'))
}
export function copyText(text: string) {
  void navigator.clipboard.writeText(text).then(() => app().toast(t('Copied to the clipboard.'), 'ok')).catch(app().fail)
}
export const regenerate = (m: Message) => void call('chat_regenerate', { message: m.id, provider: app().picked?.provider ?? null, model: app().picked?.model ?? null }).catch(app().fail)
function step(d: number) {
  const { conversations, active, select, go } = app()
  if (!conversations.length) return
  const i = conversations.findIndex((c) => c.id === active)
  void select(conversations[(i + d + conversations.length) % conversations.length].id)
  go('assistant')
}
export function setRail(rail: boolean) {
  localStorage.setItem('nexus-rail', rail ? '1' : '0')
  app().set({ rail })
}
const screen = (s: Parameters<ReturnType<typeof app>['go']>[0]) => () => app().go(s)

export interface Command { label: string; icon: string; group: string; run: () => void; /** Handled by Windows, not by this window. */ global?: boolean }
/** Everything a key can do. The same list feeds the settings, the overview of shortcuts and the search. */
export const COMMANDS: Record<string, Command> = {
  openApp: { group: 'Everywhere in Windows', label: 'Open NEXUS', icon: 'external', global: true, run: () => {} },
  quickAssistant: { group: 'Everywhere in Windows', label: 'Quick assistant', icon: 'bolt', global: true, run: () => void call('window_action', { action: 'quick' }) },
  newConversation: { group: 'Conversation', label: 'New Conversation', icon: 'plus', run: () => newChat() },
  privateChat: { group: 'Conversation', label: 'New private conversation', icon: 'incognito', run: () => newChat(true) },
  focusComposer: { group: 'Conversation', label: 'Go to the message field', icon: 'edit', run: focusComposer },
  attach: { group: 'Conversation', label: 'Attach files', icon: 'clip', run: () => { if (app().screen !== 'dashboard') app().go('assistant'); void pickFiles() } },
  screenshot: { group: 'Conversation', label: 'Ask about my screen', icon: 'camera', run: () => void grabScreen() },
  findInChat: { group: 'Conversation', label: 'Find in this conversation', icon: 'search', run: () => { app().go('assistant'); app().set({ find: app().find ?? '' }); setTimeout(() => document.getElementById('find')?.focus(), 30) } },
  nextChat: { group: 'Conversation', label: 'Next conversation', icon: 'chevronDown', run: () => step(1) },
  previousChat: { group: 'Conversation', label: 'Previous conversation', icon: 'chevronUp', run: () => step(-1) },
  copyLast: { group: 'Conversation', label: 'Copy the last reply', icon: 'copy', run: () => { const m = lastReply(); if (m) copyText(m.content) } },
  regenerate: { group: 'Conversation', label: 'Answer again', icon: 'refresh', run: () => { const m = app().messages.at(-1); if (m?.role === 'assistant' && !app().busy.has(m.conversationId)) regenerate(m) } },
  models: { group: 'Conversation', label: 'Choose a model', icon: 'cpu', run: () => { app().go('assistant'); setTimeout(() => window.dispatchEvent(new Event('nexus-models')), 60) } },
  clearChat: { group: 'Conversation', label: 'Clear Chat', icon: 'trash', run: confirmClear },
  voice: { group: 'Voice', label: 'Speak', icon: 'mic', run: toggleVoice },
  conversationMode: { group: 'Voice', label: 'Talk with NEXUS', icon: 'wave', run: startTalk },
  speakReplies: { group: 'Voice', label: 'Read replies aloud', icon: 'speaker', run: () => { const v = !app().settings.speakReplies; if (!v) stopSpeaking(); void app().save({ speakReplies: v }); app().toast(v ? t('Replies are read aloud.') : t('Replies are no longer read aloud.')) } },
  readLast: { group: 'Voice', label: 'Read the last reply, or stop', icon: 'speaker', run: () => { if (useVoiceState.getState().speaking) return stopSpeaking(); const m = lastReply(); if (m) void speak(m.content) } },
  dashboard: { group: 'Screens', label: 'Dashboard', icon: 'home', run: screen('dashboard') },
  assistant: { group: 'Screens', label: 'Assistant', icon: 'chat', run: screen('assistant') },
  system: { group: 'Screens', label: 'System', icon: 'monitor', run: screen('system') },
  activity: { group: 'Screens', label: 'Activity', icon: 'list', run: screen('activity') },
  settings: { group: 'Screens', label: 'Settings', icon: 'gear', run: screen('settings') },
  search: { group: 'Tools', label: 'Search everything', icon: 'search', run: open({ kind: 'palette' }) },
  newTask: { group: 'Tools', label: 'New task', icon: 'checkbox', run: open({ kind: 'task' }) },
  calendar: { group: 'Tools', label: 'Calendar', icon: 'calendar', run: open({ kind: 'calendar' }) },
  workspace: { group: 'Tools', label: 'Workspace', icon: 'layers', run: open({ kind: 'workspace', tab: 'tasks' }) },
  briefing: { group: 'Tools', label: 'Daily briefing', icon: 'sun', run: open({ kind: 'briefing' }) },
  focusTimer: { group: 'Tools', label: 'Focus session', icon: 'target', run: open({ kind: 'focus' }) },
  insights: { group: 'Tools', label: 'Your insights', icon: 'chart', run: open({ kind: 'insights' }) },
  zoomIn: { group: 'View', label: 'Zoom in', icon: 'zoomIn', run: () => app().zoom(app().settings.uiScale + 0.1) },
  zoomOut: { group: 'View', label: 'Zoom out', icon: 'zoomOut', run: () => app().zoom(app().settings.uiScale - 0.1) },
  zoomReset: { group: 'View', label: 'Normal size', icon: 'search', run: () => app().zoom(1) },
  sidebar: { group: 'View', label: 'Narrow or wide sidebar', icon: 'sidebar', run: () => setRail(!app().rail) },
  fullscreen: { group: 'View', label: 'Full screen', icon: 'expand', run: () => void call('window_action', { action: 'fullscreen' }) },
  theme: { group: 'View', label: 'Light or dark', icon: 'sun', run: () => void app().save({ theme: document.documentElement.dataset.theme === 'light' ? 'dark' : 'light' }) },
  cheatSheet: { group: 'View', label: 'All shortcuts', icon: 'keyboard', run: open({ kind: 'cheatSheet' }) },
  help: { group: 'View', label: 'Help', icon: 'book', run: open({ kind: 'help' }) },
}
export const GROUPS = ['Everywhere in Windows', 'Conversation', 'Voice', 'Screens', 'Tools', 'View']

/** Tiles the user can put on the dashboard. */
export const QUICK: Record<string, { icon: string; label: string; run: () => void }> = {
  task: { icon: 'play', label: 'Start New Task', run: open({ kind: 'task' }) },
  calendar: { icon: 'calendar', label: 'Open Calendar', run: open({ kind: 'calendar' }) },
  info: { icon: 'monitor', label: 'System Info', run: open({ kind: 'info' }) },
  updates: { icon: 'download', label: 'Check Updates', run: open({ kind: 'updates' }) },
  clear: { icon: 'trash', label: 'Clear Data', run: open({ kind: 'clearData' }) },
  workflow: { icon: 'bolt', label: 'Run Workflow', run: open({ kind: 'workspace', tab: 'workflows' }) },
  briefing: { icon: 'sun', label: 'Daily briefing', run: open({ kind: 'briefing' }) },
  focus: { icon: 'target', label: 'Focus session', run: open({ kind: 'focus' }) },
  talk: { icon: 'wave', label: 'Talk with NEXUS', run: startTalk },
  insights: { icon: 'chart', label: 'Your insights', run: open({ kind: 'insights' }) },
  health: { icon: 'heart', label: 'Computer health', run: open({ kind: 'health' }) },
  notes: { icon: 'document', label: 'Notes', run: open({ kind: 'workspace', tab: 'notes' }) },
  reminders: { icon: 'bell', label: 'Reminders', run: open({ kind: 'workspace', tab: 'reminders' }) },
  screenshot: { icon: 'camera', label: 'Ask about my screen', run: () => void grabScreen() },
  private: { icon: 'incognito', label: 'Private chat', run: () => newChat(true) },
  compare: { icon: 'branch', label: 'Compare models', run: open({ kind: 'compare' }) },
  documents: { icon: 'folder', label: 'Search documents', run: open({ kind: 'workspace', tab: 'documents' }) },
  shortcuts: { icon: 'keyboard', label: 'All shortcuts', run: open({ kind: 'cheatSheet' }) },
}

/** Commands typed after a slash. `insert` ones wait for text, the others run at once. */
export const slash = (): { key: string; hint: string; icon: string; insert?: string; run?: () => void }[] => [
  { key: '/status', hint: t('Live readings of this computer'), icon: 'monitor', run: () => void app().send('/status') },
  { key: '/task', hint: t('Add a task'), icon: 'checkbox', insert: '/task ' },
  { key: '/note', hint: t('Save a note'), icon: 'document', insert: '/note ' },
  { key: '/remind', hint: t('Remind me, for example 10m Stretch'), icon: 'bell', insert: '/remind 10m ' },
  { key: '/remember', hint: t('Keep a fact for later conversations'), icon: 'brain', insert: '/remember ' },
  { key: '/briefing', hint: t('What matters today'), icon: 'sun', run: open({ kind: 'briefing' }) },
  { key: '/focus', hint: t('Start a focus session'), icon: 'target', run: open({ kind: 'focus' }) },
  { key: '/talk', hint: t('Speak with {name} without typing', { name: botName(app().settings) }), icon: 'wave', run: startTalk },
  { key: '/screen', hint: t('Attach a picture of the screen'), icon: 'camera', run: () => void grabScreen() },
  { key: '/clipboard', hint: t('Insert the copied text'), icon: 'copy', run: () => void pasteClipboard() },
  { key: '/private', hint: t('Conversation that is not kept'), icon: 'incognito', run: () => newChat(true) },
  { key: '/help', hint: t('All commands'), icon: 'book', run: () => void app().send('/help') },
]
export async function pasteClipboard() {
  try {
    const text = (await call<string>('clipboard_text')).trim()
    if (!text) return app().toast(t('There is no text on the clipboard.'))
    const { draft, set } = app()
    set({ draft: `${draft.trimEnd()}${draft.trim() ? '\n\n' : ''}${text.slice(0, 20_000)}\n\n`.replace(/^\/clipboard\s*/, '') })
    focusComposer()
  } catch (e) { app().fail(e) }
}

/** Ways to go on from a reply, chosen from what the reply contains. */
export function followUps(m: Message): { label: string; text?: string; run?: () => void }[] {
  const c = m.content, out: { label: string; text?: string; run?: () => void }[] = []
  if (/```/.test(c)) out.push({ label: t('Explain the code'), text: t('Explain this code step by step.') })
  if (c.length > 700) out.push({ label: t('Make it shorter'), text: t('Summarise that in a few sentences.') })
  if ((c.match(/^\s*(?:[-*]|\d+[.)])\s+/gm)?.length ?? 0) >= 3) out.push({ label: t('Turn into tasks'), run: () => void toTasks(c) })
  out.push({ label: t('Explain simply'), text: t('Explain that in simple words, with an example.') }, { label: t('Go deeper'), text: t('Tell me more about the most important point.') })
  if (c.length <= 700) out.push({ label: t('What next?'), text: t('What would you do next?') })
  return out.slice(0, 4)
}
export const listItems = (c: string) => [...c.matchAll(/^\s*(?:[-*]|\d+[.)])\s+(?:\[[ x]\]\s*)?(.+)$/gm)].map((x) => x[1].replace(/[*_`]/g, '').trim()).filter(Boolean).slice(0, 15)
function toTasks(c: string) {
  const items = listItems(c)
  app().open({
    kind: 'confirm', title: t('Add {n} tasks?', { n: items.length }), body: items.map((x) => `• ${x.slice(0, 110)}`).join('\n'), action: t('Add tasks'),
    run: async () => { try { for (const title of items) await call('task_add', { title: title.slice(0, 200), detail: '', due: null }); app().toast(t('{n} tasks added.', { n: items.length }), 'ok') } catch (e) { app().fail(e) } },
  })
}
