import { layoutNow, resetLayout } from './layout'
import { placeBar } from '../components/Board'
import { confirmClear, grabScreen, pickFiles } from '../components/Composer'
import { toggleCard } from './cards'
import type { Conversation, Message, Screen } from './types'
import { botName, useApp, type Modal } from '../store/app'
import { englishName, t } from './i18n'
import { call } from './ipc'
import { speak, startTalk, stopSpeaking, toggleVoice, useVoiceState } from './voice'

const app = () => useApp.getState()
const open = (m: Modal) => () => app().open(m)
const lastReply = (): Message | undefined => app().messages.findLast((m) => m.role === 'assistant' && m.content)

export const focusComposer = () => setTimeout(() => document.getElementById('composer')?.focus(), 50)
export function newChat(secret = false, folder = '') {
  void app().select(null).catch(app().fail)
  // At once, not when the state of the model is known: a quick first message must be private as well.
  app().set({ secret, folder })
  app().go('assistant')
  focusComposer()
  if (secret) app().toast(t('Private conversation. It is deleted when NEXUS closes.'))
}
export function copyText(text: string) {
  void navigator.clipboard.writeText(text).then(() => app().toast(t('Copied to the clipboard.'), 'ok')).catch(app().fail)
}
export const regenerate = (m: Message) => void call('chat_regenerate', { message: m.id, provider: app().picked?.provider ?? null, model: app().picked?.model ?? null }).catch(app().fail)
export function saveAsNote(m: Message) {
  void call('item_save', { kind: 'notes', item: { id: 0, title: m.content.split('\n')[0].replace(/[#*]/g, '').slice(0, 80) || 'NEXUS', body: m.content, updatedAt: 0 } }).then(() => app().toast(t('Saved to your notes.'), 'ok')).catch(app().fail)
}
export function branch(m: Message) {
  void call<{ id: number }>('conversation_branch', { message: m.id }).then((c) => app().select(c.id)).then(() => app().toast(t('You are now in the branch.'), 'ok')).catch(app().fail)
}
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
/** A wide sidebar becomes narrow and the other way round. In a small window it opens over the page. */
export const toggleSidebar = () => void window.dispatchEvent(new Event('nexus-sidebar'))
const screen = (s: Parameters<ReturnType<typeof app>['go']>[0]) => () => app().go(s)

/** The menu of a conversation, also reachable by keys. */
export function conversationItems(c: Conversation): { label: string; icon: string; danger?: boolean; run: () => void }[] {
  const { select, go, fail } = app()
  const patch = (p: object) => call('conversation_update', { id: c.id, patch: p }).catch(fail)
  return [
    { label: t('Open'), icon: 'chat', run: () => { void select(c.id); go('assistant') } },
    { label: t('Rename'), icon: 'edit', run: open({ kind: 'prompt', title: t('Rename conversation'), label: t('Title'), value: c.title, action: t('Rename'), run: (v) => void patch({ title: v }) }) },
    { label: c.pinned ? t('Unpin') : t('Pin'), icon: 'pin', run: () => void patch({ pinned: !c.pinned }) },
    { label: t('Move to folder'), icon: 'folder', run: open({ kind: 'prompt', title: t('Move to folder'), label: t('Folder name (empty for none)'), value: c.folder, action: t('Move'), run: (v) => void patch({ folder: v }) }) },
    { label: t('Export as Markdown'), icon: 'upload', run: () => void call('conversation_export', { id: c.id }).catch(fail) },
    { label: t('Delete'), icon: 'trash', danger: true, run: open({ kind: 'confirm', title: t('Delete conversation?'), body: t('“{title}” and its {n} messages will be permanently deleted.', { title: c.title, n: c.messages }), action: t('Delete'), danger: true, run: () => call('conversation_delete', { id: c.id }).catch(fail) }) },
  ]
}
/** Runs one entry of that menu for the open conversation. */
const chat = (n: number) => () => {
  const c = app().conversations.find((x) => x.id === app().active)
  if (c) conversationItems(c)[n].run()
  else app().toast(t('Open a conversation first.'))
}
const withReply = (f: (m: Message) => void) => () => { const m = lastReply(); if (m) f(m); else app().toast(t('There is no reply yet.')) }
/** Asks for a change of the last reply. */
const follow = (text: () => string) => withReply(() => { app().go('assistant'); void app().send(text()) })
const flip = (key: 'voiceActivation' | 'highContrast' | 'writeWithVoice', on: string, off: string) => () => { const v = !app().settings[key]; void app().save({ [key]: v }); app().toast(t(v ? on : off)) }
const step2 = (v: number, d: number, lo: number, hi: number) => Math.round(Math.min(hi, Math.max(lo, v + d)) * 100) / 100
function resize(key: 'textScale' | 'iconScale', d: number) {
  const v = d ? step2(app().settings[key] ?? 1, d, 0.8, key === 'textScale' ? 2 : 1.6) : 1
  void app().save({ [key]: v })
  app().toast(`${key === 'textScale' ? t('Text size') : t('Icon size')}: ${Math.round(v * 100)}%`)
}
function pace(d: number) { const v = step2(app().settings.ttsRate, d, 0.5, 2); void app().save({ ttsRate: v }); app().toast(`${t('Speaking speed')}: ${Math.round(v * 100)}%`) }
function scrollThread(end: boolean) { app().go('assistant'); setTimeout(() => { const b = document.querySelector('.thread'); b?.scrollTo({ top: end ? b.scrollHeight : 0 }) }, 40) }
const SCREENS: Screen[] = ['dashboard', 'assistant', 'system', 'activity', 'settings']
const turn = (d: number) => () => app().go(SCREENS[(SCREENS.indexOf(app().screen) + d + SCREENS.length) % SCREENS.length])
const page = (tab: string) => () => app().go('settings', tab)
export function newNote() {
  app().open({ kind: 'prompt', title: t('New note'), label: t('Note'), value: '', action: t('Save'), run: (v) => { if (v.trim()) void call('item_save', { kind: 'notes', item: { id: 0, title: v.trim().slice(0, 200), body: '', updatedAt: 0 } }).then(() => app().toast(t('Saved to your notes.'), 'ok')).catch(app().fail) } })
}
const ACCENTS = ['blue', 'teal', 'green', 'violet', 'magenta', 'amber']
const native = (id: string) => () => void call('desktop_shortcut', { id }).catch(app().fail)

export interface Command { label: string; icon: string; group: string; run: () => void; /** Handled by Windows, not by this window. */ global?: boolean; /** Also works by itself while NEXUS has the keyboard. */ inside?: boolean }
/** Everything a key can do. The same list feeds the settings, the overview of shortcuts, the tooltips and the search. */
export const COMMANDS: Record<string, Command> = {
  openApp: { group: 'Everywhere in Windows', label: 'Open NEXUS', icon: 'external', global: true, run: () => {} },
  quickAssistant: { group: 'Everywhere in Windows', label: 'Quick assistant', icon: 'bolt', global: true, run: () => void call('window_action', { action: 'quick' }) },
  talkAnywhere: { group: 'Everywhere in Windows', label: 'Open NEXUS and talk', icon: 'wave', global: true, run: () => { if (useVoiceState.getState().talk === 'off') startTalk() } },
  askScreen: { group: 'Everywhere in Windows', label: 'Ask about what is on the screen', icon: 'camera', global: true, run: () => void grabScreen() },
  askClipboard: { group: 'Everywhere in Windows', label: 'Ask about the copied text', icon: 'copy', global: true, run: () => void pasteClipboard() },
  quickNote: { group: 'Everywhere in Windows', label: 'Write a note', icon: 'document', global: true, run: newNote },
  quickTask: { group: 'Everywhere in Windows', label: 'Add a task', icon: 'checkbox', global: true, run: open({ kind: 'task' }) },
  briefingAnywhere: { group: 'Everywhere in Windows', label: 'Show the daily briefing', icon: 'sun', global: true, run: open({ kind: 'briefing' }) },
  focusAnywhere: { group: 'Everywhere in Windows', label: 'Start focusing', icon: 'target', global: true, run: open({ kind: 'focus' }) },
  systemAnywhere: { group: 'Everywhere in Windows', label: 'Show the system monitor', icon: 'monitor', global: true, run: screen('system') },
  saveScreenshot: { group: 'Everywhere in Windows', label: 'Save a screenshot', icon: 'palette', global: true, run: native('saveScreenshot') },
  muteSound: { group: 'Everywhere in Windows', label: 'Mute or unmute the computer', icon: 'speaker', global: true, run: native('muteSound') },
  playPause: { group: 'Everywhere in Windows', label: 'Play or pause music', icon: 'play', global: true, run: native('playPause') },
  keepOnTop: { group: 'Everywhere in Windows', label: 'Keep the current window on top', icon: 'layers', global: true, run: native('keepOnTop') },
  stopVoice: { group: 'Everywhere in Windows', label: 'Silence NEXUS', icon: 'stop', global: true, run: stopSpeaking },
  conversationMode: { group: 'Everywhere in Windows', label: 'Talk with NEXUS', icon: 'wave', global: true, inside: true, run: startTalk },

  dictateAnywhere: { group: 'Everywhere in Windows', label: 'Dictate into any program', icon: 'mic', global: true, run: () => {} },
  writeTools: { group: 'Everywhere in Windows', label: 'Improve or translate marked text', icon: 'edit', global: true, run: () => {} },

  newConversation: { group: 'Conversation', label: 'New Conversation', icon: 'plus', run: () => newChat() },
  privateChat: { group: 'Conversation', label: 'New private conversation', icon: 'incognito', run: () => newChat(true) },
  focusComposer: { group: 'Conversation', label: 'Go to the message field', icon: 'edit', run: focusComposer },
  attach: { group: 'Conversation', label: 'Attach files', icon: 'clip', run: () => { if (app().screen !== 'dashboard') app().go('assistant'); void pickFiles() } },
  screenshot: { group: 'Conversation', label: 'Ask about my screen', icon: 'camera', run: () => void grabScreen() },
  pasteCopied: { group: 'Conversation', label: 'Insert the copied text', icon: 'copy', run: () => void pasteClipboard() },
  stopReply: { group: 'Conversation', label: 'Stop the reply', icon: 'stop', run: () => { stopSpeaking(); if (app().active != null) void call('chat_cancel', { conversation: app().active }).catch(app().fail) } },
  findInChat: { group: 'Conversation', label: 'Find in this conversation', icon: 'search', run: () => { app().go('assistant'); app().set({ find: app().find ?? '' }); setTimeout(() => document.getElementById('find')?.focus(), 30) } },
  nextChat: { group: 'Conversation', label: 'Next conversation', icon: 'chevronDown', run: () => step(1) },
  previousChat: { group: 'Conversation', label: 'Previous conversation', icon: 'chevronUp', run: () => step(-1) },
  firstMessage: { group: 'Conversation', label: 'Start of the conversation', icon: 'chevronUp', run: () => scrollThread(false) },
  lastMessage: { group: 'Conversation', label: 'End of the conversation', icon: 'chevronDown', run: () => scrollThread(true) },
  allChats: { group: 'Conversation', label: 'All conversations', icon: 'chat', run: open({ kind: 'conversations' }) },
  renameChat: { group: 'Conversation', label: 'Rename this conversation', icon: 'edit', run: chat(1) },
  pinChat: { group: 'Conversation', label: 'Pin or unpin this conversation', icon: 'pin', run: chat(2) },
  moveChat: { group: 'Conversation', label: 'Move this conversation to a folder', icon: 'folder', run: chat(3) },
  exportChat: { group: 'Conversation', label: 'Export this conversation', icon: 'upload', run: chat(4) },
  deleteChat: { group: 'Conversation', label: 'Delete this conversation', icon: 'trash', run: chat(5) },
  clearChat: { group: 'Conversation', label: 'Clear Chat', icon: 'trash', run: confirmClear },
  models: { group: 'Conversation', label: 'Choose a model', icon: 'cpu', run: () => { app().go('assistant'); setTimeout(() => window.dispatchEvent(new Event('nexus-models')), 60) } },
  compareModels: { group: 'Conversation', label: 'Compare two models', icon: 'branch', run: open({ kind: 'compare' }) },

  copyLast: { group: 'Last reply', label: 'Copy the last reply', icon: 'copy', run: () => { const m = lastReply(); if (m) copyText(m.content) } },
  regenerate: { group: 'Last reply', label: 'Answer again', icon: 'refresh', run: () => { const m = app().messages.at(-1); if (m?.role === 'assistant' && !app().busy.has(m.conversationId)) regenerate(m) } },
  editLast: { group: 'Last reply', label: 'Edit my last message', icon: 'edit', run: () => { const m = app().messages.findLast((x) => x.role === 'user'); if (!m) return; app().go('assistant'); setTimeout(() => window.dispatchEvent(new CustomEvent('nexus-edit', { detail: m.id })), 60) } },
  saveLast: { group: 'Last reply', label: 'Save the last reply', icon: 'star', run: withReply((m) => void call('message_star', { id: m.id, on: !m.starred }).then(() => app().select(m.conversationId)).then(() => app().toast(m.starred ? t('Removed from your saved messages.') : t('Saved. Find it in the workspace under Saved.'), 'ok')).catch(app().fail)) },
  noteLast: { group: 'Last reply', label: 'Turn the last reply into a note', icon: 'document', run: withReply(saveAsNote) },
  tasksLast: { group: 'Last reply', label: 'Turn the last reply into tasks', icon: 'checkbox', run: withReply((m) => (listItems(m.content).length ? toTasks(m.content) : app().toast(t('The last reply contains no list.')))) },
  branchLast: { group: 'Last reply', label: 'Branch from the last reply', icon: 'branch', run: withReply(branch) },
  shorter: { group: 'Last reply', label: 'Ask for a shorter version', icon: 'min', run: follow(() => t('Summarise that in a few sentences.')) },
  simpler: { group: 'Last reply', label: 'Ask for a simpler version', icon: 'person', run: follow(() => t('Explain that in simple words, with an example.')) },
  deeper: { group: 'Last reply', label: 'Ask for more detail', icon: 'zoomIn', run: follow(() => t('Tell me more about the most important point.')) },
  whatNext: { group: 'Last reply', label: 'Ask what to do next', icon: 'chevronRight', run: follow(() => t('What would you do next?')) },
  translateLast: { group: 'Last reply', label: 'Translate the last reply', icon: 'globe', run: follow(() => `Translate your last reply into ${app().settings.language === 'en' ? 'French' : 'English'}, or into ${englishName(app().settings.language)} if it already is in that language.`) },

  voice: { group: 'Voice', label: 'Speak', icon: 'mic', run: toggleVoice },
  speakReplies: { group: 'Voice', label: 'Read replies aloud', icon: 'speaker', run: () => { const v = !app().settings.speakReplies; if (!v) stopSpeaking(); void app().save({ speakReplies: v }); app().toast(v ? t('Replies are read aloud.') : t('Replies are no longer read aloud.')) } },
  readLast: { group: 'Voice', label: 'Read the last reply, or stop', icon: 'speaker', run: () => { if (useVoiceState.getState().speaking) return stopSpeaking(); const m = lastReply(); if (m) void speak(m.content) } },
  faster: { group: 'Voice', label: 'Speak faster', icon: 'chevronRight', run: () => pace(0.1) },
  slower: { group: 'Voice', label: 'Speak more slowly', icon: 'chevronLeft', run: () => pace(-0.1) },
  writeAlong: { group: 'Voice', label: 'Write along with the voice', icon: 'edit', run: flip('writeWithVoice', 'Replies are written while the voice speaks.', 'Replies are written at once, the voice follows.') },
  handsFree: { group: 'Voice', label: 'Listen for “Nexus”', icon: 'mic', run: flip('voiceActivation', 'Listening for “Nexus” is on.', 'Listening for “Nexus” is off.') },

  dashboard: { group: 'Screens', label: 'Dashboard', icon: 'home', run: screen('dashboard') },
  assistant: { group: 'Screens', label: 'Assistant', icon: 'chat', run: screen('assistant') },
  system: { group: 'Screens', label: 'System', icon: 'monitor', run: screen('system') },
  activity: { group: 'Screens', label: 'Activity', icon: 'list', run: screen('activity') },
  settings: { group: 'Screens', label: 'Settings', icon: 'gear', run: screen('settings') },
  nextScreen: { group: 'Screens', label: 'Next screen', icon: 'chevronRight', run: turn(1) },
  previousScreen: { group: 'Screens', label: 'Previous screen', icon: 'chevronLeft', run: turn(-1) },
  providerSettings: { group: 'Screens', label: 'Settings of the AI providers', icon: 'key', run: page('providers') },
  localSettings: { group: 'Screens', label: 'Settings of the local models', icon: 'cpu', run: page('local') },
  voiceSettings: { group: 'Screens', label: 'Settings of the voice', icon: 'mic', run: page('voice') },
  lookSettings: { group: 'Screens', label: 'Settings of the appearance', icon: 'palette', run: page('appearance') },
  accessSettings: { group: 'Screens', label: 'Settings for accessibility', icon: 'person', run: page('accessibility') },
  privacySettings: { group: 'Screens', label: 'Settings of privacy and permissions', icon: 'shield', run: page('privacy') },
  keySettings: { group: 'Screens', label: 'Settings of the shortcuts', icon: 'keyboard', run: page('shortcuts') },

  search: { group: 'Tools', label: 'Search everything', icon: 'search', run: open({ kind: 'palette' }) },
  newTask: { group: 'Tools', label: 'New task', icon: 'checkbox', run: open({ kind: 'task' }) },
  newNote: { group: 'Tools', label: 'New note', icon: 'document', run: newNote },
  notes: { group: 'Tools', label: 'Notes', icon: 'document', run: open({ kind: 'workspace', tab: 'notes' }) },
  reminders: { group: 'Tools', label: 'Reminders', icon: 'bell', run: open({ kind: 'workspace', tab: 'reminders' }) },
  prompts: { group: 'Tools', label: 'Saved prompts', icon: 'chat', run: open({ kind: 'workspace', tab: 'prompts' }) },
  savedMessages: { group: 'Tools', label: 'Saved messages', icon: 'star', run: open({ kind: 'workspace', tab: 'saved' }) },
  workflows: { group: 'Tools', label: 'Workflows', icon: 'bolt', run: open({ kind: 'workspace', tab: 'workflows' }) },
  documents: { group: 'Tools', label: 'Search documents', icon: 'folder', run: open({ kind: 'workspace', tab: 'documents' }) },
  meeting: { group: 'Tools', label: 'Meeting notes', icon: 'mic', run: open({ kind: 'meeting' }) },
  calendar: { group: 'Tools', label: 'Calendar', icon: 'calendar', run: open({ kind: 'calendar' }) },
  workspace: { group: 'Tools', label: 'Workspace', icon: 'layers', run: open({ kind: 'workspace', tab: 'tasks' }) },
  briefing: { group: 'Tools', label: 'Daily briefing', icon: 'sun', run: open({ kind: 'briefing' }) },
  focusTimer: { group: 'Tools', label: 'Focus session', icon: 'target', run: open({ kind: 'focus' }) },
  insights: { group: 'Tools', label: 'Your insights', icon: 'chart', run: open({ kind: 'insights' }) },

  health: { group: 'This computer', label: 'Computer health', icon: 'heart', run: open({ kind: 'health' }) },
  systemCheck: { group: 'This computer', label: 'Run a system check', icon: 'scan', run: () => void call('system_check').then(() => app().toast(t('The check is done. The result is in the activity.'), 'ok')).catch(app().fail) },
  systemInfo: { group: 'This computer', label: 'System Info', icon: 'info', run: open({ kind: 'info' }) },
  processList: { group: 'This computer', label: 'Process List', icon: 'process', run: open({ kind: 'processes' }) },
  batteryInfo: { group: 'This computer', label: 'Battery', icon: 'batteryV', run: open({ kind: 'battery' }) },
  networkInfo: { group: 'This computer', label: 'Network', icon: 'wifi', run: open({ kind: 'network' }) },
  diskInfo: { group: 'This computer', label: 'Disk Usage', icon: 'disk', run: open({ kind: 'disks' }) },
  temperatureInfo: { group: 'This computer', label: 'Temperature', icon: 'thermometer', run: open({ kind: 'temperature' }) },
  systemLogs: { group: 'This computer', label: 'System Logs', icon: 'list', run: open({ kind: 'logs' }) },
  connection: { group: 'This computer', label: 'Connection', icon: 'pulse', run: open({ kind: 'status' }) },
  filterActivity: { group: 'This computer', label: 'Search the activity', icon: 'sliders', run: () => { app().go('activity'); setTimeout(() => window.dispatchEvent(new Event('nexus-filter')), 60) } },

  zoomIn: { group: 'View', label: 'Zoom in', icon: 'zoomIn', run: () => app().zoom(app().settings.uiScale + 0.1) },
  zoomOut: { group: 'View', label: 'Zoom out', icon: 'zoomOut', run: () => app().zoom(app().settings.uiScale - 0.1) },
  zoomReset: { group: 'View', label: 'Normal size', icon: 'search', run: () => app().zoom(1) },
  textLarger: { group: 'View', label: 'Larger text', icon: 'zoomIn', run: () => resize('textScale', 0.1) },
  textSmaller: { group: 'View', label: 'Smaller text', icon: 'zoomOut', run: () => resize('textScale', -0.1) },
  textNormal: { group: 'View', label: 'Normal text', icon: 'document', run: () => resize('textScale', 0) },
  iconsLarger: { group: 'View', label: 'Larger icons', icon: 'plusCircle', run: () => resize('iconScale', 0.1) },
  iconsSmaller: { group: 'View', label: 'Smaller icons', icon: 'min', run: () => resize('iconScale', -0.1) },
  cards: { group: 'View', label: 'Choose cards', icon: 'grid', run: () => app().open({ kind: 'cards', screen: app().screen === 'settings' ? 'dashboard' : app().screen }) },
  sideColumn: { group: 'View', label: 'Show or hide the right column', icon: 'sidebar', run: () => { const id = { assistant: 'assistantSide', activity: 'activitySide' }[app().screen as string]; if (id) toggleCard(id); else app().toast(t('The assistant and the activity have a right column.')) } },
  sidebarSide: { group: 'View', label: 'Sidebar to the other side', icon: 'swap', run: () => placeBar(layoutNow().bar?.right ? 'left' : 'right') },
  sidebarFree: { group: 'View', label: 'Let the sidebar lie freely', icon: 'external', run: () => placeBar(layoutNow().bar?.free ? 'left' : 'free') },
  resetLayout: { group: 'View', label: 'Put all cards back in their place', icon: 'refresh', run: () => resetLayout() },
  sidebar: { group: 'View', label: 'Narrow or wide sidebar', icon: 'sidebar', run: toggleSidebar },
  fullscreen: { group: 'View', label: 'Full screen', icon: 'expand', run: () => void call('window_action', { action: 'fullscreen' }) },
  theme: { group: 'View', label: 'Light or dark', icon: 'sun', run: () => void app().save({ theme: document.documentElement.dataset.theme === 'light' ? 'dark' : 'light' }) },
  accent: { group: 'View', label: 'Next accent colour', icon: 'palette', run: () => void app().save({ accent: ACCENTS[(ACCENTS.indexOf(app().settings.accent) + 1) % ACCENTS.length] }) },
  highContrast: { group: 'View', label: 'High contrast', icon: 'eye', run: flip('highContrast', 'High contrast is on.', 'High contrast is off.') },

  cheatSheet: { group: 'Help and window', label: 'All shortcuts', icon: 'keyboard', run: open({ kind: 'cheatSheet' }) },
  help: { group: 'Help and window', label: 'Help', icon: 'book', run: open({ kind: 'help' }) },
  tour: { group: 'Help and window', label: 'Take the tour', icon: 'play', run: () => { app().go('dashboard'); app().set({ tour: true, settingsTab: 'general' }) } },
  news: { group: 'Help and window', label: 'What is new', icon: 'star', run: open({ kind: 'news' }) },
  updates: { group: 'Help and window', label: 'Check Updates', icon: 'download', run: open({ kind: 'updates' }) },
  quit: { group: 'Help and window', label: 'Quit NEXUS', icon: 'close', run: () => void call('window_action', { action: 'quit' }) },
}
export const GROUPS = ['Everywhere in Windows', 'Conversation', 'Last reply', 'Voice', 'Screens', 'Tools', 'This computer', 'View', 'Help and window']

/** Tiles the user can put on the dashboard. */
export const QUICK: Record<string, { icon: string; label: string; tip: string; run: () => void }> = {
  task: { icon: 'play', label: 'Start New Task', tip: 'Adds a task to your timeline, with a time if you like.', run: open({ kind: 'task' }) },
  calendar: { icon: 'calendar', label: 'Open Calendar', tip: 'A month view with your tasks and reminders.', run: open({ kind: 'calendar' }) },
  info: { icon: 'monitor', label: 'System Info', tip: 'Processor, memory, graphics, storage and Windows version.', run: open({ kind: 'info' }) },
  updates: { icon: 'download', label: 'Check Updates', tip: 'Looks for a newer NEXUS and installs it.', run: open({ kind: 'updates' }) },
  clear: { icon: 'trash', label: 'Clear Data', tip: 'Choose which stored data to delete. Nothing is deleted before you confirm.', run: open({ kind: 'clearData' }) },
  workflow: { icon: 'bolt', label: 'Run Workflow', tip: 'Several steps with one click, such as opening the programs you work with.', run: open({ kind: 'workspace', tab: 'workflows' }) },
  briefing: { icon: 'sun', label: 'Daily briefing', tip: 'Tasks, reminders, weather and the state of the computer on one page.', run: open({ kind: 'briefing' }) },
  focus: { icon: 'target', label: 'Focus session', tip: 'A countdown that holds back notifications while you work.', run: open({ kind: 'focus' }) },
  talk: { icon: 'wave', label: 'Talk with NEXUS', tip: 'A spoken conversation: NEXUS listens, answers aloud and listens again.', run: startTalk },
  meeting: { icon: 'mic', label: 'Meeting notes', tip: 'Writes down what is said in a call or a lesson and sums it up.', run: open({ kind: 'meeting' }) },
  insights: { icon: 'chart', label: 'Your insights', tip: 'How you use NEXUS, counted on this computer only.', run: open({ kind: 'insights' }) },
  health: { icon: 'heart', label: 'Computer health', tip: 'A score with advice for storage, memory and battery.', run: open({ kind: 'health' }) },
  notes: { icon: 'document', label: 'Notes', tip: 'All your notes.', run: open({ kind: 'workspace', tab: 'notes' }) },
  reminders: { icon: 'bell', label: 'Reminders', tip: 'All your reminders, once or repeated.', run: open({ kind: 'workspace', tab: 'reminders' }) },
  screenshot: { icon: 'camera', label: 'Ask about my screen', tip: 'Takes a picture of the screen without NEXUS and attaches it to your question.', run: () => void grabScreen() },
  private: { icon: 'incognito', label: 'Private chat', tip: 'A conversation that is deleted when NEXUS closes.', run: () => newChat(true) },
  compare: { icon: 'branch', label: 'Compare models', tip: 'Asks two models the same question and shows the answers side by side.', run: open({ kind: 'compare' }) },
  documents: { icon: 'folder', label: 'Search documents', tip: 'Searches the text of files in the folders you have allowed.', run: open({ kind: 'workspace', tab: 'documents' }) },
  shortcuts: { icon: 'keyboard', label: 'All shortcuts', tip: 'Every key combination on one page.', run: open({ kind: 'cheatSheet' }) },
  cards: { icon: 'grid', label: 'Choose cards', tip: 'Show or hide the cards of each screen.', run: open({ kind: 'cards', screen: 'dashboard' }) },
  note: { icon: 'edit', label: 'New note', tip: 'Write down a thought in one line.', run: newNote },
  processes: { icon: 'process', label: 'Process List', tip: 'Running programs with their use of processor and memory.', run: open({ kind: 'processes' }) },
  windowsSettings: { icon: 'gear', label: 'Windows settings', tip: 'Opens the settings of Windows.', run: () => void call('windows_settings', { page: 'home' }).catch(app().fail) },
}
/** Most tiles that fit on the dashboard. */
export const QUICK_MAX = 12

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
