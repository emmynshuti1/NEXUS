/** "Ctrl+Shift+K" from a key event, or null while only modifiers are down. A modifier or function key is required. */
export function shortcutFrom(e: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>): string | null {
  if (['Control', 'Alt', 'Shift', 'Meta', 'AltGraph'].includes(e.key)) return null
  const fn = /^F\d{1,2}$/.test(e.key)
  if (!e.ctrlKey && !e.altKey && !fn) return null
  const key = /^Key[A-Z]$/.test(e.code) ? e.code[3] : /^Digit\d$/.test(e.code) ? e.code[5] : e.code === 'Space' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', key].filter(Boolean).join('+')
}
export const sameShortcut = (a: string | undefined, b: string) => !!a && a.toLowerCase() === b.toLowerCase()
