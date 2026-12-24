import { useApp } from '../store/app'
import { useFit } from './fit'
import { t } from './i18n'
import type { Screen } from './types'

/** Nothing stored means the design decides: normal cards are shown, extra cards when the window has room for them. */
export type CardState = 'on' | 'off' | 'fold'
export interface CardDef { screen: Screen; title: string; icon: string; /** Appears by itself only in a window with room to spare. */ extra?: boolean; /** Can be folded to its title. */ fold?: boolean; tip: string }

export const CARDS: Record<string, CardDef> = {
  hero: { screen: 'dashboard', title: 'Welcome and globe', icon: 'globe', tip: 'The greeting, the globe and whether NEXUS is ready.' },
  feed: { screen: 'dashboard', title: 'Activity feed', icon: 'pulse', tip: 'The latest things NEXUS and you have done. Click a line for its details.' },
  cpu: { screen: 'dashboard', title: 'Processor', icon: 'cpu', tip: 'How busy the processor is right now. The line below shows the last minute. Short peaks are normal.' },
  memory: { screen: 'dashboard', title: 'Memory', icon: 'memory', tip: 'How much working memory is in use. Above 85% the computer may become slow.' },
  storage: { screen: 'dashboard', title: 'Storage', icon: 'storage', tip: 'How full the drives are. Windows needs about 10% of free space to work well.' },
  battery: { screen: 'dashboard', title: 'Battery', icon: 'battery', tip: 'Charge of the battery, and whether the computer is plugged in.' },
  timeline: { screen: 'dashboard', title: 'Mission timeline', icon: 'checkbox', tip: 'Your tasks with their time and state. Click one to open the task list.' },
  monitor: { screen: 'dashboard', title: 'System monitor', icon: 'trefoil', tip: 'Processor, memory, disk and network over the last 24 hours. Dashed parts are times when NEXUS was closed.' },
  quick: { screen: 'dashboard', title: 'Quick commands', icon: 'grid', tip: 'Buttons for what you do often. The pencil lets you choose which ones are here.' },
  recent: { screen: 'dashboard', title: 'Recent conversations', icon: 'chat', tip: 'The conversations you used last. Click one to continue it.' },
  reminders: { screen: 'dashboard', title: 'Coming up', icon: 'bell', extra: true, tip: 'Reminders and tasks with a time, the next one first.' },
  notes: { screen: 'dashboard', title: 'Notes', icon: 'document', extra: true, tip: 'Your latest notes. Type a line and press Enter to add one.' },
  healthCard: { screen: 'dashboard', title: 'Computer health', icon: 'heart', extra: true, tip: 'A score from storage, memory, battery and uptime, with advice when something needs care.' },
  dashComposer: { screen: 'dashboard', title: 'Message field', icon: 'edit', tip: 'The line at the bottom where you ask NEXUS.' },
  assistantSide: { screen: 'assistant', title: 'Right column', icon: 'sidebar', tip: 'All cards beside the conversation. Hide them to give the conversation the whole width.' },
  core: { screen: 'assistant', title: 'AI core status', icon: 'brain', fold: true, tip: 'The model that answers, how much text it can hold at once, and how reliably its provider has answered.' },
  stats: { screen: 'assistant', title: 'Conversation stats', icon: 'chart', fold: true, tip: 'Counts over all your conversations. The small lines show the last days.' },
  actionsA: { screen: 'assistant', title: 'Quick actions', icon: 'bolt', fold: true, tip: 'Buttons for the most common steps.' },
  saved: { screen: 'assistant', title: 'Saved messages', icon: 'star', extra: true, fold: true, tip: 'Messages you marked with a star. Click one to open its conversation.' },
  gauges: { screen: 'system', title: 'System monitor', icon: 'monitor', tip: 'Live readings of this computer, renewed every two seconds.' },
  live: { screen: 'system', title: 'Live system statistics', icon: 'trefoil', tip: 'Temperature, graphics, network speed and how long the computer has been running.' },
  history: { screen: 'system', title: 'System activity', icon: 'pulse', tip: 'Processor and memory over time. Dashed parts are times when NEXUS was closed or the computer was asleep.' },
  info: { screen: 'system', title: 'System information', icon: 'vault', tip: 'What this computer is made of.' },
  hardware: { screen: 'system', title: 'Hardware overview', icon: 'cpu', tip: 'The four main parts at a glance.' },
  logs: { screen: 'system', title: 'System logs', icon: 'scan', tip: 'Technical events of NEXUS and this computer.' },
  quickS: { screen: 'system', title: 'Quick commands', icon: 'grid', tip: 'Detailed views of single parts of the computer.' },
  programs: { screen: 'system', title: 'Top programs', icon: 'process', extra: true, tip: 'The programs that use the most memory, renewed every ten seconds.' },
  drives: { screen: 'system', title: 'Drives', icon: 'disk', extra: true, tip: 'Every drive with its used and free space.' },
  activitySide: { screen: 'activity', title: 'Right column', icon: 'sidebar', tip: 'All cards beside the event stream.' },
  feedL: { screen: 'activity', title: 'Live activity feed', icon: 'pulse', fold: true, tip: 'The latest events in short form.' },
  logsL: { screen: 'activity', title: 'System logs', icon: 'scan', fold: true, tip: 'Technical events of NEXUS and this computer.' },
  actionsL: { screen: 'activity', title: 'Quick actions', icon: 'bolt', fold: true, tip: 'Buttons for the most common steps.' },
  kinds: { screen: 'activity', title: 'Kinds of events', icon: 'chart', extra: true, fold: true, tip: 'How the latest events are spread over the categories.' },
  actComposer: { screen: 'activity', title: 'Message field', icon: 'edit', tip: 'The line at the bottom where you ask NEXUS.' },
}

export const resolve = (id: string, stored: Record<string, string> | undefined, tall: boolean): CardState => {
  const s = stored?.[id], d = CARDS[id]
  if (s === 'off' || s === 'on') return s
  if (s === 'fold') return d.fold ? 'fold' : 'on'
  return d.extra && !tall ? 'off' : 'on'
}
export function useCards() {
  const stored = useApp((s) => s.settings.cards), tall = useFit((s) => s.tall)
  return (id: string) => resolve(id, stored, tall)
}
/** Visible cards of a row, in order. */
export const visible = (get: (id: string) => CardState, ids: string[]) => ids.filter((x) => get(x) !== 'off')

export function setCard(id: string, to: CardState | null, quiet = false) {
  const { settings, save, toast } = useApp.getState()
  const old = settings.cards ?? {}, cards = { ...old }
  if (to == null) delete cards[id]
  else cards[id] = to
  void save({ cards })
  if (to === 'off' && !quiet) toast(t('“{name}” is hidden.', { name: t(CARDS[id].title) }), 'info', { label: t('Undo'), run: () => void save({ cards: old }) })
}
export const toggleCard = (id: string) => setCard(id, resolve(id, useApp.getState().settings.cards, useFit.getState().tall) === 'off' ? 'on' : 'off')
export function resetCards(screen?: Screen) {
  const { settings, save } = useApp.getState()
  void save({ cards: screen ? Object.fromEntries(Object.entries(settings.cards ?? {}).filter(([k]) => CARDS[k]?.screen !== screen)) : {} })
}
