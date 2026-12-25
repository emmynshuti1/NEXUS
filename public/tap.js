// Collects a tenth of a second of sound and passes it on as 16-bit numbers.
registerProcessor('tap', class extends AudioWorkletProcessor {
  constructor() { super(); this.b = new Int16Array(1600); this.n = 0 }
  process(inputs) {
    const c = inputs[0][0]
    if (c) for (let i = 0; i < c.length; i++) {
      this.b[this.n++] = Math.max(-1, Math.min(1, c[i])) * 32767
      if (this.n === this.b.length) { this.port.postMessage(this.b.buffer, [this.b.buffer]); this.b = new Int16Array(1600); this.n = 0 }
    }
    return true
  }
})
