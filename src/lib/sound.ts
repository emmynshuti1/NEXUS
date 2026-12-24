import { useApp } from '../store/app'

/** Short, quiet tones made on the spot. There are no sound files. */
const NOTES = { send: [[520, 0, 0.05], [780, 0.045, 0.07]], reply: [[660, 0, 0.07], [990, 0.07, 0.12]], listen: [[880, 0, 0.06]], stop: [[440, 0, 0.08]], done: [[523, 0, 0.1], [659, 0.1, 0.1], [784, 0.2, 0.2]], error: [[220, 0, 0.14]] } as const
let ctx: AudioContext | null = null
let idle = 0
export function cue(name: keyof typeof NOTES) {
  const s = useApp.getState().settings
  if (!s.sounds || typeof AudioContext === 'undefined') return
  ctx ??= new AudioContext()
  void ctx.resume()
  for (const [f, at, len] of NOTES[name]) {
    const o = ctx.createOscillator(), g = ctx.createGain(), t0 = ctx.currentTime + at
    o.type = 'sine'
    o.frequency.value = f
    g.gain.setValueAtTime(0, t0)
    g.gain.linearRampToValueAtTime(0.05, t0 + 0.01)
    g.gain.exponentialRampToValueAtTime(0.0004, t0 + len)
    o.connect(g).connect(ctx.destination)
    o.start(t0)
    o.stop(t0 + len + 0.02)
  }
  // An open audio device costs a little energy, so it is let go when nothing follows.
  clearTimeout(idle)
  idle = window.setTimeout(() => void ctx?.suspend(), 1500)
}
