import { soundEnabled } from './soundSetting'

let sharedAudioCtx: AudioContext | null = null
let noiseBuffer: AudioBuffer | null = null

function audioCtx(): AudioContext | null {
  if (!soundEnabled() || typeof window === 'undefined') return null
  const Ctor = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext
  if (!Ctor) return null
  try {
    if (!sharedAudioCtx) {
      sharedAudioCtx = new Ctor()
    }
    if (sharedAudioCtx.state === 'suspended') {
      void sharedAudioCtx.resume().catch(() => {})
    }
    return sharedAudioCtx
  } catch {
    return null
  }
}

function getNoiseBuffer(ctx: AudioContext): AudioBuffer {
  if (noiseBuffer && noiseBuffer.sampleRate === ctx.sampleRate) {
    return noiseBuffer
  }
  const length = Math.floor(ctx.sampleRate * 0.14)
  const buf = ctx.createBuffer(1, length, ctx.sampleRate)
  const data = buf.getChannelData(0)
  for (let i = 0; i < length; i += 1) {
    data[i] = (Math.random() * 2 - 1) * Math.exp(-i / (ctx.sampleRate * 0.035))
  }
  noiseBuffer = buf
  return buf
}

type SynthKind = 'bloop' | 'pop' | 'slap' | 'boing'
const NORMAL_SOUNDS: readonly SynthKind[] = ['bloop', 'pop', 'slap', 'boing']

function playBloop(ctx: AudioContext, now: number) {
  const osc = ctx.createOscillator()
  const gain = ctx.createGain()
  osc.type = 'sine'
  const base = 240 + Math.random() * 140
  osc.frequency.setValueAtTime(base, now)
  osc.frequency.exponentialRampToValueAtTime(base * 2.4, now + 0.11)

  gain.gain.setValueAtTime(0.001, now)
  gain.gain.exponentialRampToValueAtTime(0.22, now + 0.015)
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.14)

  osc.connect(gain).connect(ctx.destination)
  osc.start(now)
  osc.stop(now + 0.15)
}

function playPop(ctx: AudioContext, now: number) {
  const osc = ctx.createOscillator()
  const gain = ctx.createGain()
  osc.type = 'triangle'
  const start = 580 + Math.random() * 180
  osc.frequency.setValueAtTime(start, now)
  osc.frequency.exponentialRampToValueAtTime(140, now + 0.085)

  gain.gain.setValueAtTime(0.25, now)
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.09)

  osc.connect(gain).connect(ctx.destination)
  osc.start(now)
  osc.stop(now + 0.1)
}

function playSlap(ctx: AudioContext, now: number) {
  // Wet splash noise burst + rubbery thump
  const src = ctx.createBufferSource()
  src.buffer = getNoiseBuffer(ctx)

  const filter = ctx.createBiquadFilter()
  filter.type = 'bandpass'
  filter.frequency.setValueAtTime(950, now)
  filter.frequency.exponentialRampToValueAtTime(320, now + 0.11)
  filter.Q.value = 1.8

  const nGain = ctx.createGain()
  nGain.gain.setValueAtTime(0.32, now)
  nGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.12)

  src.connect(filter).connect(nGain).connect(ctx.destination)
  src.start(now)

  const thump = ctx.createOscillator()
  const tGain = ctx.createGain()
  thump.type = 'sine'
  thump.frequency.setValueAtTime(210, now)
  thump.frequency.exponentialRampToValueAtTime(75, now + 0.09)
  tGain.gain.setValueAtTime(0.22, now)
  tGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.1)

  thump.connect(tGain).connect(ctx.destination)
  thump.start(now)
  thump.stop(now + 0.11)
}

function playBoing(ctx: AudioContext, now: number) {
  const osc = ctx.createOscillator()
  const lfo = ctx.createOscillator()
  const lfoGain = ctx.createGain()
  const gain = ctx.createGain()

  osc.type = 'sine'
  const base = 185 + Math.random() * 40
  osc.frequency.setValueAtTime(base, now)
  osc.frequency.exponentialRampToValueAtTime(base * 1.9, now + 0.24)

  lfo.frequency.setValueAtTime(26, now)
  lfoGain.gain.setValueAtTime(28, now)
  lfo.connect(lfoGain).connect(osc.frequency)

  gain.gain.setValueAtTime(0.001, now)
  gain.gain.exponentialRampToValueAtTime(0.2, now + 0.015)
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.26)

  osc.connect(gain).connect(ctx.destination)
  lfo.start(now)
  osc.start(now)
  lfo.stop(now + 0.27)
  osc.stop(now + 0.27)
}

function playGoldenChime(ctx: AudioContext, now: number) {
  // Sparkling C5 -> E5 -> G5 -> C6 -> E6 arpeggio
  const notes = [523.25, 659.25, 783.99, 1046.5, 1318.51]
  notes.forEach((freq, idx) => {
    const t = now + idx * 0.055
    const osc = ctx.createOscillator()
    const gain = ctx.createGain()
    osc.type = idx % 2 === 0 ? 'sine' : 'triangle'
    osc.frequency.setValueAtTime(freq, t)

    gain.gain.setValueAtTime(0.001, t)
    gain.gain.exponentialRampToValueAtTime(0.18, t + 0.012)
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.28)

    osc.connect(gain).connect(ctx.destination)
    osc.start(t)
    osc.stop(t + 0.3)
  })
}

export function playTroutSound(golden: boolean): void {
  const ctx = audioCtx()
  if (!ctx) return
  try {
    const now = ctx.currentTime
    if (golden) {
      playGoldenChime(ctx, now)
      return
    }
    const kind = NORMAL_SOUNDS[Math.floor(Math.random() * NORMAL_SOUNDS.length)]
    if (kind === 'bloop') playBloop(ctx, now)
    else if (kind === 'pop') playPop(ctx, now)
    else if (kind === 'slap') playSlap(ctx, now)
    else playBoing(ctx, now)
  } catch {
    // Web Audio errors must never break interaction.
  }
}
