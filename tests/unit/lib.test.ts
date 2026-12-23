import { afterEach, describe, expect, it } from 'vitest'
import { autoZoom } from '../../src/App'
import { bytes, clock, dayLabel, duration, modelLabel, rate, setHour12, size, temp, tokens } from '../../src/lib/format'
import { bubbleFrame, panelFrame } from '../../src/lib/frames'
import { shortcutFrom, sameShortcut } from '../../src/lib/shortcuts'
import { resample, speakable, wake } from '../../src/lib/voice'
import { timeTicks } from '../../src/components/charts'
import { applyChat } from '../../src/store/app'
import type { Message } from '../../src/lib/types'

afterEach(() => setHour12(true))
describe('formatting', () => {
  it('shows midnight and noon correctly', () => {
    expect(clock(new Date(2025, 5, 16, 0, 5, 9))).toBe('12:05:09 AM')
    expect(clock(new Date(2025, 5, 16, 12, 0, 0), false)).toBe('12:00 PM')
    setHour12(false)
    expect(clock(new Date(2025, 5, 16, 0, 5, 9))).toBe('00:05:09')
  })
  it('uses honest units', () => {
    expect(bytes(8 * 1024 ** 3)).toBe('8 GB')
    expect(bytes(2.7 * 1024 ** 3)).toBe('2.7 GB')
    expect(size(3350272259)).toBe('3.4 GB')
    expect(rate(500)).toBe('500 B/s')
    expect(rate(12.4 * 1048576)).toBe('12.4 MB/s')
    expect([tokens(8192), tokens(131072), tokens(1_000_000), tokens(200_000)]).toEqual(['8K', '128K', '1M', '200K'])
    expect(duration(102720)).toBe('1d 4h 32m')
    expect(temp(52, 'F')).toBe('126°F')
  })
  it('labels days by calendar date, not by elapsed hours', () => {
    const now = new Date(2025, 5, 16, 0, 30).getTime()
    expect(dayLabel(new Date(2025, 5, 15, 23, 59).getTime(), now)).toBe('Yesterday')
    expect(dayLabel(new Date(2025, 5, 16, 23, 0).getTime(), now)).toBe('Today')
  })
  it('writes model names as in the design', () => {
    expect(modelLabel('gemma3:4b')).toBe('GEMMA 3 : 4B')
    expect(modelLabel('phi4-mini:latest')).toBe('PHI 4 MINI')
  })
})
describe('shortcuts', () => {
  const e = (o: object) => ({ key: '', code: '', ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...o })
  it('needs a modifier or a function key', () => {
    expect(shortcutFrom(e({ key: 'a', code: 'KeyA' }))).toBeNull()
    expect(shortcutFrom(e({ key: 'Control', ctrlKey: true }))).toBeNull()
    expect(shortcutFrom(e({ key: 'n', code: 'KeyN', ctrlKey: true }))).toBe('Ctrl+N')
    expect(shortcutFrom(e({ key: ' ', code: 'Space', ctrlKey: true, altKey: true }))).toBe('Ctrl+Alt+Space')
    expect(shortcutFrom(e({ key: 'F8', code: 'F8' }))).toBe('F8')
    expect(sameShortcut('ctrl+n', 'Ctrl+N')).toBe(true)
    expect(sameShortcut('', '')).toBe(false)
  })
})
describe('voice', () => {
  it('reacts only to phrases that begin with the wake word', () => {
    expect(wake('Nexus, what time is it?')).toBe('what time is it?')
    expect(wake('Hey Nexus')).toBe('')
    expect(wake('I read about the nexus of trade')).toBeNull()
  })
  it('resamples to 16 kHz without clipping artefacts', () => {
    const out = resample(new Float32Array(48000).fill(2), 48000)
    expect([out.length, Math.max(...out)]).toEqual([16000, 32767])
  })
  it('reads prose, not markup', () => {
    expect(speakable('## Title\n**bold** `x` [link](http://a.b)\n```js\ncode()\n```')).toBe('Title bold x link Code is shown on screen.')
  })
})
describe('charts and frames', () => {
  it('puts ticks on round times', () => {
    const from = new Date(2025, 5, 16, 0, 7).getTime()
    expect(timeTicks(from, from + 20 * 3_600_000, true).map((t) => t.label)).toEqual(['4AM', '8AM', '12PM', '4PM', '8PM'])
  })
  it('produces valid SVG', () => {
    for (const f of [panelFrame({ corner: '#fff', edge: '#fff', edgeMid: '#fff', inner: '#fff', glow: 1, ticks: 'both' }), bubbleFrame(1, false)]) {
      const doc = new DOMParser().parseFromString(decodeURIComponent(f.slice(24, -2)), 'image/svg+xml')
      expect(doc.querySelector('parsererror')).toBeNull()
    }
  })
  it('scales the interface within readable limits', () => {
    expect(autoZoom(1678, 937, 1)).toBe(1)
    expect(autoZoom(3840, 2160, 1)).toBeCloseTo(2.29, 1)
    expect(autoZoom(1280, 720, 1)).toBe(0.84)
    expect(autoZoom(3440, 1440, 1)).toBeCloseTo(1.54, 1)
  })
})
describe('chat events', () => {
  const m = (id: number, x = {}) => ({ id, conversationId: 1, role: 'assistant', content: '', reasoning: '', status: 'streaming', tools: [], ...x }) as unknown as Message
  it('streams, finishes, truncates, and ignores duplicates', () => {
    let l = applyChat([], { type: 'start', conversationId: 1, user: m(1, { role: 'user' }), assistant: m(2) })
    l = applyChat(l, { type: 'start', conversationId: 1, user: m(1), assistant: m(2) })
    expect(l).toHaveLength(2)
    l = applyChat(l, { type: 'delta', conversationId: 1, id: 2, text: 'Hel', reasoning: 'r' })
    l = applyChat(l, { type: 'delta', conversationId: 1, id: 2, text: 'lo', reasoning: '' })
    expect([l[1].content, l[1].reasoning]).toEqual(['Hello', 'r'])
    l = applyChat(l, { type: 'done', conversationId: 1, message: m(2, { content: 'Hello', status: 'ok' }) })
    expect(l[1].status).toBe('ok')
    expect(applyChat(l, { type: 'truncate', conversationId: 1, from: 2 })).toHaveLength(1)
  })
})
