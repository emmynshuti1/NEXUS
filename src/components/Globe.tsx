/* eslint-disable react-hooks/rules-of-hooks -- WebGL has a method named useProgram */
import { useEffect, useRef } from 'react'
import { LAND } from '../assets/landmask'
import { useApp } from '../store/app'

/* The globe: one shaded disc, one rotating point cloud, and orbits on a 2D overlay. Frame rate is capped and drawing
   stops completely while the window is hidden, unfocused motion is off, or the quality setting asks for a still image. */

const QUAD_V = `attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}`
const QUAD_F = `precision highp float;uniform vec2 c;uniform float R;uniform float glow;
float h(float n){return fract(sin(n)*43758.5453);}
void main(){vec2 q=(gl_FragCoord.xy-c)/R;float d=length(q);float a=atan(q.y,q.x);
float pole=.55+.45*pow(abs(q.y)/max(d,.001),2.);
vec3 col=vec3(0.);float al=0.;
if(d<1.){float f=pow(d,4.);col+=vec3(.0,.16,.42)*f*.85+vec3(.0,.042,.125)*(1.-f);col+=vec3(.01,.25,.62)*smoothstep(.4,1.,d)*pow(max(0.,-q.y),1.8)*.6;col+=vec3(.0,.12,.36)*smoothstep(.45,1.,d)*pow(max(0.,q.y),2.)*.7;al=.95;}
float e=abs(d-1.);
float n=.82+.18*sin(a*23.+sin(a*7.)*3.);float rim=exp(-e*105.)*.95*n+exp(-e*30.)*.42;
vec3 g=vec3(.16,.68,1.)*rim*pole*1.1+vec3(.01,.38,.93)*exp(-e*11.)*.36*pole*glow;
if(d>1.){g+=vec3(0.,.22,.66)*exp(-(d-1.)*3.4)*.24*glow;
float r1=smoothstep(.006,.0,abs(d-1.055))*.34;float r2=smoothstep(.006,0.,abs(d-1.37))*.09*step(.3,h(floor(a*9.)));float r3=smoothstep(.007,0.,abs(d-1.82))*.07*step(.45,h(floor(a*7.)+9.));
g+=vec3(.12,.5,1.)*(r1+r2+r3);
g+=vec3(.1,.55,1.)*exp(-abs(q.x)*7.)*exp(-(abs(q.y)-1.)*5.)*.75*glow*step(1.,abs(q.y));}
col+=g;al=max(al,clamp(max(max(g.r,g.g),g.b),0.,1.));gl_FragColor=vec4(col,al);}`
const PT_V = `attribute vec4 a;uniform float s,R,px,soft;uniform vec2 c,v;varying float o;varying float b;
void main(){float cs=cos(s),sn=sin(s);vec3 p=vec3(a.x*cs+a.z*sn,a.y,-a.x*sn+a.z*cs);float t=.42;p=vec3(p.x,p.y*cos(t)-p.z*sin(t),p.y*sin(t)+p.z*cos(t));
float d=length(p.xy);o=p.z>0.?(.26+.74*smoothstep(.2,.95,d)):.10*smoothstep(.6,1.,d);b=a.w;
o*=a.w>.95?.9:a.w>.5?.62:.40;if(p.y<-.45)o*=1.25;
gl_Position=vec4(((c+p.xy*R*.992)/v)*2.-1.,0.,1.);gl_PointSize=soft>.5?(a.w>.5?9.*px:0.):(a.w>.95?2.1:a.w>.5?1.4:1.2)*px;if(soft>.5)o*=a.w>.5?.034:0.;}`
const PT_F = `precision mediump float;varying float o;varying float b;void main(){vec2 q=gl_PointCoord-.5;float d=smoothstep(.5,.1,length(q));
vec3 k=b>.95?vec3(.45,.86,1.):b>.5?vec3(.07,.44,.95):vec3(.05,.38,.92);gl_FragColor=vec4(k*o*d,o*d);}`

function cloud(n: number): Float32Array {
  const bin = atob(LAND)
  const land = (lat: number, lon: number) => {
    const r = Math.min(179, Math.max(0, Math.floor(90 - lat))), c = Math.floor(lon + 180) % 360, i = r * 360 + c
    return (bin.charCodeAt(i >> 3) >> (i & 7)) & 1
  }
  const out: number[] = []
  const gold = Math.PI * (3 - Math.sqrt(5))
  let seed = 7
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  for (let i = 0; i < n; i++) {
    const y = 1 - (i / (n - 1)) * 2, r = Math.sqrt(1 - y * y), th = gold * i
    // A little disorder keeps the lattice from showing as a pattern.
    const jx = (rnd() - 0.5) * 0.022, jz = (rnd() - 0.5) * 0.022
    const x = Math.cos(th) * r + jx, z = Math.sin(th) * r + jz
    const on = land((Math.asin(y) * 180) / Math.PI, (Math.atan2(x, z) * 180) / Math.PI)
    const k = rnd()
    if (on ? k < 0.85 : k < 0.3) out.push(x, y, z, on ? 0.5 + rnd() * 0.46 : k < 0.007 ? 0.97 : rnd() * 0.5)
  }
  return new Float32Array(out)
}

function program(gl: WebGLRenderingContext, v: string, f: string) {
  const p = gl.createProgram()!
  for (const [type, src] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]] as const) {
    const s = gl.createShader(type)!
    gl.shaderSource(s, src)
    gl.compileShader(s)
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader')
    gl.attachShader(p, s)
  }
  gl.linkProgram(p)
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error('link')
  return p
}

/** Orbit ellipses in units of the globe radius: centre, half axes, tilt, and nodes as angles. */
const ORBITS = [
  { x: -0.073, y: -0.17, a: 1.645, b: 0.44, r: -0.126, nodes: [[Math.PI, 1], [0, 1]], speed: 0.021 },
  { x: 0.042, y: -0.2, a: 1.405, b: 0.53, r: 0.17, nodes: [[3.05, 0], [3.52, 0], [-0.05, 0], [0.42, 0]], speed: -0.017 },
  { x: -0.014, y: 0.063, a: 1.17, b: 0.17, r: 0.0, nodes: [[Math.PI, 0], [0, 0]], speed: 0.03 },
]

/** The fixed specks around the globe. Drawn once per size and then copied. */
function stars(g: CanvasRenderingContext2D, cx: number, cy: number, R: number) {
  let seed = 11
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  for (let i = 0; i < 190; i++) {
    const a = rnd() * Math.PI * 2, d = R * (1.08 + rnd() * 1.25), k = rnd()
    const x = cx + Math.cos(a) * d, y = cy + Math.sin(a) * d * 0.9
    g.globalAlpha = 0.2 + k * 0.7 * Math.max(0.25, 1.5 - d / R / 1.7)
    if (k > 0.86) {
      const s = 3 + rnd() * 7
      g.strokeStyle = '#2f8fe0'
      g.lineWidth = 1
      g.beginPath(); g.moveTo(x, y); g.lineTo(x + Math.cos(a + 0.9) * s, y + Math.sin(a + 0.9) * s); g.stroke()
    } else {
      g.fillStyle = k > 0.7 ? '#58c4ff' : '#1f6fc0'
      const s = k > 0.7 ? 1.1 : 0.7
      g.beginPath(); g.arc(x, y, s, 0, 7); g.fill()
    }
  }
  g.globalAlpha = 1
}

// The orbits were measured against a slightly larger globe.
const G = 1.036, DY = -0.012
type Orbit = (typeof ORBITS)[number]
const on = (o: Orbit, t: number, cx: number, cy: number, R: number): [number, number] => {
  const ex = o.a * Math.cos(t), ey = o.b * Math.sin(t), c = Math.cos(o.r), s = Math.sin(o.r)
  return [cx + (o.x + ex * c - ey * s) * R * G, cy + (o.y + DY + ex * s + ey * c) * R * G]
}
const hidden = (t: number, [x, y]: [number, number], cx: number, cy: number, R: number) => Math.sin(t) < 0 && Math.hypot(x - cx, y - cy) < R * 0.995

/** The lines of the orbits. They never move, so they are drawn once together with the specks. */
function orbits(g: CanvasRenderingContext2D, cx: number, cy: number, R: number) {
  const N = 180
  g.strokeStyle = '#2b93ea'
  g.lineWidth = 1
  for (const o of ORBITS) {
    let prev = on(o, 0, cx, cy, R)
    for (let i = 1; i <= N; i++) {
      const t = (i / N) * Math.PI * 2, p = on(o, t, cx, cy, R)
      if (!hidden(t, p, cx, cy, R)) {
        const inside = Math.hypot(p[0] - cx, p[1] - cy) < R
        const mid = inside ? Math.min(1, Math.abs(p[0] - cx) / (R * 0.75)) : 1
        g.globalAlpha = (inside ? 0.15 + 0.5 * mid : 0.72) * (o.a < 1.2 ? 0.6 : 1)
        g.beginPath(); g.moveTo(...prev); g.lineTo(...p); g.stroke()
      }
      prev = p
    }
  }
  g.globalAlpha = 1
}
function overlay(g: CanvasRenderingContext2D, sky: HTMLCanvasElement, w: number, h: number, cx: number, cy: number, R: number, time: number, glow: number) {
  g.clearRect(0, 0, w, h)
  g.drawImage(sky, 0, 0, w, h)
  for (const o of ORBITS) {
    for (const [n, big] of o.nodes) {
      const t = n + time * o.speed, p = on(o, t, cx, cy, R)
      if (hidden(((t % 6.283) + 6.283) % 6.283, p, cx, cy, R)) continue
      const r = big ? 9 : 5.5
      const rg = g.createRadialGradient(...p, 0, ...p, r)
      rg.addColorStop(0, '#bff3ff'); rg.addColorStop(0.22, '#3fb8ff'); rg.addColorStop(1, 'rgba(0,110,255,0)')
      g.globalAlpha = big ? 1 : 0.85
      g.fillStyle = rg
      g.beginPath(); g.arc(...p, r * (0.8 + 0.2 * glow), 0, 7); g.fill()
      g.fillStyle = '#d9fbff'
      g.beginPath(); g.arc(...p, big ? 1.8 : 1.2, 0, 7); g.fill()
    }
  }
  g.globalAlpha = 1
}

/** Software drawing for computers without WebGL: the same picture, once, without motion. */
function still(g: CanvasRenderingContext2D, cx: number, cy: number, R: number, pts: Float32Array) {
  const rg = g.createRadialGradient(cx, cy, R * 0.5, cx, cy, R * 1.5)
  rg.addColorStop(0, 'rgba(1,9,28,.95)'); rg.addColorStop(0.3, 'rgba(0,40,110,.9)'); rg.addColorStop(0.5, 'rgba(60,190,255,1)'); rg.addColorStop(0.54, 'rgba(0,90,230,.5)'); rg.addColorStop(1, 'rgba(0,60,180,0)')
  g.fillStyle = rg
  g.fillRect(cx - R * 1.5, cy - R * 1.5, R * 3, R * 3)
  for (let i = 0; i < pts.length; i += 4) {
    const [x, y, z, b] = pts.slice(i, i + 4), c = Math.cos(0.42), s = Math.sin(0.42)
    if (y * s + z * c < 0) continue
    g.globalAlpha = b > 0.5 ? 0.6 : 0.25
    g.fillStyle = b > 0.93 ? '#9eefff' : '#2190ff'
    g.fillRect(cx + x * R, cy - (y * c - z * s) * R, 1.2, 1.2)
  }
  g.globalAlpha = 1
}

/** Pictures a second. The globe turns once in four minutes, so few are enough, and every one costs power. */
export function pace(high: boolean, focused: boolean, battery: boolean, thinking: boolean): number {
  // A model on this computer needs the whole processor.
  if (thinking) return 3
  if (!focused) return battery ? 3 : 5
  return battery ? 8 : high ? 15 : 10
}

export function Globe({ cx, cy, r, onFrame }: { cx: number; cy: number; r: number; onFrame?: (time: number) => void }) {
  const gl3 = useRef<HTMLCanvasElement>(null)
  const top = useRef<HTMLCanvasElement>(null)
  const quality = useApp((s) => s.settings.globeQuality)
  const glow = useApp((s) => s.settings.glow)
  const anim = useApp((s) => s.settings.animations)
  const rm = useApp((s) => s.settings.reducedMotion)
  const visible = useApp((s) => s.visible)

  useEffect(() => {
    const A = gl3.current!, B = top.current!
    if (quality === 'off') return
    const box = A.parentElement!
    const moving = visible && quality !== 'static' && document.documentElement.dataset.motion !== 'off'
    const pts = cloud(quality === 'high' ? 21000 : 9000)
    const g2 = B.getContext('2d')!
    const sky = document.createElement('canvas')
    let gl: WebGLRenderingContext | null = null
    let draw = (_: number) => {}
    let free = () => {}
    let W = 0, H = 0, D = 1
    const place = () => ({ x: cx * W, y: cy * H, R: r * H })
    try {
      gl = A.getContext('webgl', { alpha: true, premultipliedAlpha: true, antialias: false, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true })
      if (!gl) throw new Error('no webgl')
      const G = gl
      const q = program(G, QUAD_V, QUAD_F), p = program(G, PT_V, PT_F)
      const qb = G.createBuffer(), pb = G.createBuffer()
      G.bindBuffer(G.ARRAY_BUFFER, qb)
      G.bufferData(G.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), G.STATIC_DRAW)
      G.bindBuffer(G.ARRAY_BUFFER, pb)
      G.bufferData(G.ARRAY_BUFFER, pts, G.STATIC_DRAW)
      const u = (pr: WebGLProgram, n: string) => G.getUniformLocation(pr, n)
      G.enable(G.BLEND)
      free = () => { G.deleteBuffer(qb); G.deleteBuffer(pb); G.deleteProgram(q); G.deleteProgram(p) }
      draw = (time) => {
        const { x, y, R } = place()
        G.viewport(0, 0, A.width, A.height)
        G.clearColor(0, 0, 0, 0)
        G.clear(G.COLOR_BUFFER_BIT)
        G.useProgram(q)
        G.bindBuffer(G.ARRAY_BUFFER, qb)
        G.enableVertexAttribArray(0)
        G.bindAttribLocation(q, 0, 'p')
        G.vertexAttribPointer(G.getAttribLocation(q, 'p'), 2, G.FLOAT, false, 0, 0)
        G.uniform2f(u(q, 'c'), x * D, (H - y) * D)
        G.uniform1f(u(q, 'R'), R * D)
        G.uniform1f(u(q, 'glow'), glow)
        G.blendFunc(G.ONE, G.ONE_MINUS_SRC_ALPHA)
        G.drawArrays(G.TRIANGLES, 0, 3)
        G.useProgram(p)
        G.bindBuffer(G.ARRAY_BUFFER, pb)
        const a = G.getAttribLocation(p, 'a')
        G.enableVertexAttribArray(a)
        G.vertexAttribPointer(a, 4, G.FLOAT, false, 0, 0)
        G.uniform2f(u(p, 'c'), x * D, (H - y) * D)
        G.uniform2f(u(p, 'v'), A.width, A.height)
        G.uniform1f(u(p, 'R'), R * D)
        G.uniform1f(u(p, 'px'), Math.max(1, D) * Math.max(1, R / 143))
        // Starts over the North Atlantic, as in the design, and takes four minutes per turn.
        G.uniform1f(u(p, 's'), 0.35 + time * 0.026)
        G.blendFunc(G.ONE, G.ONE)
        // First a wide soft pass that lets the continents glow, then the points themselves.
        for (const soft of [1, 0]) { G.uniform1f(u(p, 'soft'), soft); G.drawArrays(G.POINTS, 0, pts.length / 4) }
      }
    } catch {
      gl = null
    }
    const paint = (time: number) => {
      const { x, y, R } = place()
      g2.setTransform(D, 0, 0, D, 0, 0)
      overlay(g2, sky, W, H, x, y, R, time, glow)
      if (gl) draw(time)
      else { g2.globalCompositeOperation = 'destination-over'; still(g2, x, y, R, pts); g2.globalCompositeOperation = 'source-over' }
    }
    let time = 0
    const resize = () => {
      const b = box.getBoundingClientRect()
      W = b.width; H = b.height
      D = Math.min(devicePixelRatio || 1, quality === 'high' ? 2 : 1)
      for (const c of [A, B, sky]) { c.width = Math.round(W * D); c.height = Math.round(H * D) }
      if (!W || !H) return
      const s = sky.getContext('2d')!, { x, y, R } = place()
      s.setTransform(D, 0, 0, D, 0, 0)
      stars(s, x, y, R)
      orbits(s, x, y, R)
      paint(time)
    }
    const ro = new ResizeObserver(resize)
    ro.observe(box)
    resize()
    let raf = 0, wait = 0, last = 0, battery = false, gone = false
    void (navigator as { getBattery?: () => Promise<{ charging: boolean; onchargingchange: (() => void) | null }> }).getBattery?.().then((b) => { battery = !b.charging; b.onchargingchange = () => { battery = !b.charging } }).catch(() => {})
    // A timer between the pictures lets the page rest. Asking for every frame of the screen would keep it busy.
    const next = () => {
      const { busy, ai } = useApp.getState()
      wait = window.setTimeout(() => { raf = requestAnimationFrame(loop) }, 1000 / pace(quality === 'high', document.hasFocus(), battery, busy.size > 0 && !!ai.local))
    }
    const loop = (now: number) => {
      if (gone) return
      time += last ? Math.min(0.4, (now - last) / 1000) : 0
      last = now
      paint(time)
      onFrame?.(time)
      next()
    }
    const halt = () => { gone = true; clearTimeout(wait); cancelAnimationFrame(raf) }
    if (moving && gl) next()
    const lost = (e: Event) => { e.preventDefault(); halt() }
    A.addEventListener('webglcontextlost', lost)
    return () => {
      halt()
      ro.disconnect()
      A.removeEventListener('webglcontextlost', lost)
      free()
    }
    // Changing what is told about each picture need not start the globe anew.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [quality, glow, anim, rm, visible, cx, cy, r])

  if (quality === 'off') return null
  return (
    <div className="globe" aria-hidden="true">
      <canvas ref={gl3} key={`a${quality}`} />
      <canvas ref={top} key={`b${quality}`} />
    </div>
  )
}
