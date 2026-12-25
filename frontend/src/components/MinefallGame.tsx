import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { ApiError, getMinigameFullState, playMinefall } from '../lib/api'
import { invalidateServerData } from '../lib/serverData'
import { demoPlayMinefall } from '../lib/demoMinigames'
import {
  clampBet,
  formatCoins,
  formatCoinsLabel,
  formatMultiplier,
  formatReturn,
  minigameFailure,
  newClientId,
  type MinigameRules,
  type Payer,
} from '../lib/minigames'
import { useI18n } from '../lib/useI18n'
import {
  BLOCK_CONFIGS,
  MINEFALL_COLS,
  MINEFALL_PITY_LIMIT,
  MINEFALL_ROWS,
  PICKAXE_CONFIGS,
  createMinefallSim,
  minefallBuyMultiplierX100,
  generateMinefallGrid,
  minefallCollisionImpulse,
  minefallCollisionSpinStep,
  stepMinefallTick,
  type BlockType,
  type MinefallRound,
  type MinefallSimState,
  type PickaxeTier,
  type ReelOutcome,
} from '../lib/minefall'
import { useStakedBalance } from '../lib/useMinigames'
import { soundEnabled } from '../lib/soundSetting'
import PayerSelect from './PayerSelect'

import dirtUrl from '../assets/minefall/dirt.png'
import stoneUrl from '../assets/minefall/stone.png'
import deepslateUrl from '../assets/minefall/deepslate.png'
import copperOreUrl from '../assets/minefall/copper_ore.png'
import redstoneOreUrl from '../assets/minefall/redstone_ore.png'
import goldOreUrl from '../assets/minefall/gold_ore.png'
import diamondOreUrl from '../assets/minefall/diamond_ore.png'
import emeraldOreUrl from '../assets/minefall/emerald_ore.png'
import tntUrl from '../assets/minefall/tnt_side.png'
import workbenchUrl from '../assets/minefall/crafting_table_front.png'

import woodenPickUrl from '../assets/minefall/wooden_pickaxe.png'
import stonePickUrl from '../assets/minefall/stone_pickaxe.png'
import ironPickUrl from '../assets/minefall/iron_pickaxe.png'
import diamondPickUrl from '../assets/minefall/diamond_pickaxe.png'

const TIERS: PickaxeTier[] = ['wooden', 'stone', 'iron', 'diamond']
const REEL_STRIP: ReelOutcome[] = ['cross', 'wooden', 'cross', 'stone', 'cross', 'iron', 'cross', 'diamond']
const AUTO_COUNTS = [10, 25, 50, 100, -1] as const // -1 = Infinite
const CANVAS_W = 880
const CANVAS_H = 520
const TILE = 60
const SHAFT_TILES_W = MINEFALL_COLS * TILE
const SHAFT_LEFT = (CANVAS_W - SHAFT_TILES_W) / 2 // 140px
const SURFACE_Y = 200 // y of row 0 grass surface when cameraY = 0

type GamePhase = 'idle' | 'spinning' | 'miss' | 'dropping' | 'result'

type Particle = {
  x: number
  y: number
  vx: number
  vy: number
  size: number
  color: string
  life: number
  maxLife: number
  kind: 'chip' | 'spark' | 'ring'
}

type FloatingText = {
  x: number
  y: number
  vy: number
  text: string
  color: string
  life: number
  maxLife: number
}

function bonusBuyCost(baseBet: number, multX100: number): number {
  return Math.max(1, Math.floor((baseBet * multX100 + 50) / 100))
}

function stepStake(current: number, direction: -1 | 1, minBet: number, maxBet: number | null, balance: number): number {
  const ladder = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 25000, 50000, 100000]
  if (direction === 1) {
    const doubled = current * 2
    const rawNext = ladder.find((v) => v > current) ?? (maxBet === null ? doubled : Math.min(maxBet, doubled))
    return clampBet(rawNext, minBet, maxBet, balance)
  }
  const prev = current > 100000 ? Math.max(100000, Math.floor(current / 2)) : ([...ladder].reverse().find((v) => v < current) ?? minBet)
  return clampBet(prev, minBet, maxBet, balance)
}

function makePixelCanvas(w: number, h: number, draw: (ctx: CanvasRenderingContext2D) => void): HTMLCanvasElement {
  const c = document.createElement('canvas')
  c.width = w
  c.height = h
  const ctx = c.getContext('2d')
  if (ctx) {
    ctx.imageSmoothingEnabled = false
    draw(ctx)
  }
  return c
}

function buildProceduralSprites() {
  const grassDirt = makePixelCanvas(16, 16, (ctx) => {
    ctx.fillStyle = '#6f4c31'
    ctx.fillRect(0, 0, 16, 16)
    const dirtSpecks = ['#593c26', '#845d3f', '#4b321f', '#785438']
    for (let y = 3; y < 16; y += 1) {
      for (let x = 0; x < 16; x += 1) {
        ctx.fillStyle = dirtSpecks[(x * 7 + y * 13) % dirtSpecks.length]
        if ((x * 11 + y * 5) % 3 === 0) ctx.fillRect(x, y, 1, 1)
      }
    }
    ctx.fillStyle = '#4f9d34'
    ctx.fillRect(0, 0, 16, 4)
    ctx.fillStyle = '#66c242'
    ctx.fillRect(0, 0, 16, 2)
    ctx.fillStyle = '#3b7d26'
    for (let x = 0; x < 16; x += 1) {
      if (x % 3 === 0) ctx.fillRect(x, 4, 1, 1)
      if (x % 5 === 1) ctx.fillRect(x, 3, 1, 2)
    }
  })

  const stoneBricks = makePixelCanvas(16, 16, (ctx) => {
    ctx.fillStyle = '#1d1927'
    ctx.fillRect(0, 0, 16, 16)
    // Brick faces
    ctx.fillStyle = '#2d283b'
    ctx.fillRect(1, 1, 14, 6)
    ctx.fillRect(0, 9, 7, 6)
    ctx.fillRect(9, 9, 7, 6)
    // Subtle bevel highlights
    ctx.fillStyle = '#3d3750'
    ctx.fillRect(1, 1, 14, 1)
    ctx.fillRect(0, 9, 7, 1)
    ctx.fillRect(9, 9, 7, 1)
    // Shadow dots
    ctx.fillStyle = '#241f30'
    ctx.fillRect(4, 3, 2, 2)
    ctx.fillRect(11, 4, 2, 1)
    ctx.fillRect(2, 12, 2, 1)
    ctx.fillRect(12, 11, 2, 2)
  })

  const slime = makePixelCanvas(16, 16, (ctx) => {
    ctx.fillStyle = '#4eb932'
    ctx.fillRect(0, 0, 16, 16)
    ctx.fillStyle = '#73e24b'
    ctx.fillRect(1, 1, 14, 14)
    ctx.fillStyle = '#34891f'
    ctx.fillRect(3, 3, 10, 10)
    ctx.fillStyle = '#97f66f'
    ctx.fillRect(2, 2, 4, 2)
    // Little slime eyes & mouth
    ctx.fillStyle = '#1a490f'
    ctx.fillRect(4, 5, 2, 2)
    ctx.fillRect(10, 5, 2, 2)
    ctx.fillRect(7, 9, 2, 2)
  })

  const upgradeArrow = makePixelCanvas(16, 16, (ctx) => {
    ctx.fillStyle = '#18374a'
    ctx.fillRect(0, 0, 16, 16)
    ctx.fillStyle = '#225976'
    ctx.fillRect(1, 1, 14, 14)
    // Cyan glowing upward arrow + "2x" flare
    ctx.fillStyle = '#16c9f6'
    ctx.fillRect(7, 2, 2, 12)
    ctx.fillRect(5, 4, 6, 2)
    ctx.fillRect(3, 6, 10, 2)
    ctx.fillStyle = '#b4f4ff'
    ctx.fillRect(7, 3, 2, 9)
    ctx.fillRect(6, 5, 4, 1)
  })

  const cross = makePixelCanvas(16, 16, (ctx) => {
    ctx.fillStyle = '#4c0d11'
    for (let i = 2; i <= 13; i += 1) {
      ctx.fillRect(i, i, 2, 2)
      ctx.fillRect(15 - i - 1, i, 2, 2)
    }
    ctx.fillStyle = '#ef4444'
    for (let i = 2; i <= 12; i += 1) {
      ctx.fillRect(i, i, 2, 2)
      ctx.fillRect(14 - i, i, 2, 2)
    }
    ctx.fillStyle = '#fca5a5'
    for (let i = 3; i <= 11; i += 2) {
      ctx.fillRect(i, i, 1, 1)
      ctx.fillRect(14 - i, i, 1, 1)
    }
  })

  const heart = makePixelCanvas(9, 8, (ctx) => {
    ctx.fillStyle = '#2b090c'
    ctx.fillRect(1, 0, 2, 1)
    ctx.fillRect(6, 0, 2, 1)
    ctx.fillRect(0, 1, 9, 3)
    ctx.fillRect(1, 4, 7, 1)
    ctx.fillRect(2, 5, 5, 1)
    ctx.fillRect(3, 6, 3, 1)
    ctx.fillRect(4, 7, 1, 1)
    ctx.fillStyle = '#ef2b3d'
    ctx.fillRect(1, 1, 2, 2)
    ctx.fillRect(6, 1, 2, 2)
    ctx.fillRect(2, 2, 5, 2)
    ctx.fillRect(2, 4, 5, 1)
    ctx.fillRect(3, 5, 3, 1)
    ctx.fillRect(4, 6, 1, 1)
    ctx.fillStyle = '#ffa8b0'
    ctx.fillRect(1, 1, 1, 1)
  })

  const cracks = [0, 1, 2, 3].map((stage) =>
    makePixelCanvas(16, 16, (ctx) => {
      ctx.fillStyle = 'rgba(0, 0, 0, 0.72)'
      ctx.fillRect(7, 6, 2, 3)
      ctx.fillRect(6, 8, 1, 2)
      if (stage >= 1) {
        ctx.fillRect(8, 5, 2, 1)
        ctx.fillRect(5, 5, 2, 2)
        ctx.fillRect(9, 9, 2, 2)
      }
      if (stage >= 2) {
        ctx.fillRect(3, 3, 2, 2)
        ctx.fillRect(11, 3, 2, 3)
        ctx.fillRect(4, 11, 2, 3)
        ctx.fillRect(11, 11, 3, 2)
      }
      if (stage >= 3) {
        ctx.fillRect(1, 7, 4, 1)
        ctx.fillRect(11, 7, 4, 1)
        ctx.fillRect(7, 1, 2, 4)
        ctx.fillRect(7, 11, 2, 4)
      }
    }),
  )

  return { grassDirt, stoneBricks, slime, upgradeArrow, cross, heart, cracks }
}

function loadImg(url: string, onLoad: () => void): HTMLImageElement {
  const img = new Image()
  img.onload = onLoad
  img.src = url
  return img
}

function colorForBlock(block: BlockType): string {
  switch (block) {
    case 'grass_dirt': return '#57a838'
    case 'dirt': return '#7b5438'
    case 'stone': return '#7d8287'
    case 'deepslate': return '#424652'
    case 'copper_ore': return '#cf774d'
    case 'redstone_ore': return '#dc2626'
    case 'gold_ore': return '#facc15'
    case 'diamond_ore': return '#38bdf8'
    case 'emerald_ore': return '#22c55e'
    case 'tnt': return '#ef4444'
    case 'upgrade_arrow': return '#22d3ee'
    case 'workbench': return '#b8824c'
    case 'slime': return '#6ae046'
    default: return '#7d8287'
  }
}

export default function MinefallGame({ payer, accounts, onChoosePayer, rules, onBack, bankCoins, demo = false, onDemoBalanceChange, notices }: {
  payer: Payer
  accounts: Payer[]
  onChoosePayer: (uuid: string) => void
  rules: MinigameRules
  onBack: () => void
  notices?: ReactNode
  bankCoins: number
  demo?: boolean
  onDemoBalanceChange?: (next: number) => void
}) {
  const { locale, t } = useI18n()
  const mfRules = rules.minefall
  const { balance, applySettled } = useStakedBalance(payer.uuid, bankCoins)
  const [bet, setBet] = useState(() => clampBet(Math.max(rules.min_bet, 10), rules.min_bet, rules.max_bet, bankCoins))
  const [pityStreak, setPityStreak] = useState(0)
  // The guarantee only covers stakes up to the smallest one that built the streak.
  const [pityMaxBet, setPityMaxBet] = useState(0)
  const [bonusTier, setBonusTier] = useState<PickaxeTier | null>(null)
  const [showBonusModal, setShowBonusModal] = useState(false)
  const [showRulesModal, setShowRulesModal] = useState(false)
  const [showAutoMenu, setShowAutoMenu] = useState(false)

  const [turbo, setTurbo] = useState(false)
  const [muted, setMuted] = useState(() => !soundEnabled())
  const [autoRemaining, setAutoRemaining] = useState<number>(0) // 0 = off, -1 = infinite, >0 = left
  const [phase, setPhase] = useState<GamePhase>('idle')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [activeRound, setActiveRound] = useState<MinefallRound | null>(null)
  const [liveMultiplierX100, setLiveMultiplierX100] = useState(0)
  const [history, setHistory] = useState<MinefallRound[]>([])

  const clampedBet = clampBet(bet, rules.min_bet, rules.max_bet, balance)
  const currentCost = bonusTier
    ? bonusBuyCost(clampedBet, minefallBuyMultiplierX100(mfRules, bonusTier))
    : clampedBet
  const canAffordRound = currentCost > 0 && currentCost <= balance && clampedBet >= rules.min_bet && (rules.max_bet === null || clampedBet <= rules.max_bet)

  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const audioCtxRef = useRef<AudioContext | null>(null)
  const autoTimerRef = useRef<number | null>(null)
  const clientIdRef = useRef<string | null>(null)
  const unmountedRef = useRef(false)

  // Animation mutable refs for smooth 60fps Canvas without React re-renders
  const simRef = useRef<MinefallSimState | null>(null)
  const previewGridRef = useRef<BlockType[][]>(generateMinefallGrid(0x5a17c91f))
  const particlesRef = useRef<Particle[]>([])
  const popupsRef = useRef<FloatingText[]>([])
  const phaseRef = useRef<GamePhase>('idle')
  const reelOutcomeRef = useRef<ReelOutcome>('cross')
  const spinOffsetRef = useRef<number>(0)
  const spinVelRef = useRef<number>(0)
  const spinTimerRef = useRef<number>(0)
  const missTimerRef = useRef<number>(0)
  const cameraYRef = useRef<number>(0)
  const shakeRef = useRef<number>(0)
  const pickAngleRef = useRef<number>(0)
  const pickSpinVelRef = useRef<number>(0)
  const pendingSettlementRef = useRef<{ balance: number; payerUuid: string; bankCoins: number } | null>(null)
  const activeRoundRef = useRef<MinefallRound | null>(null)
  const turboRef = useRef(turbo)
  const mutedRef = useRef(muted)
  const bonusTierRef = useRef<PickaxeTier | null>(bonusTier)
  const pityStreakRef = useRef(pityStreak)
  const pityReadyRef = useRef(false)
  const balanceRef = useRef(balance)
  const tRef = useRef(t)
  const applySettledRef = useRef(applySettled)

  useEffect(() => { phaseRef.current = phase }, [phase])
  useEffect(() => { turboRef.current = turbo }, [turbo])
  useEffect(() => { mutedRef.current = muted }, [muted])
  useEffect(() => { bonusTierRef.current = bonusTier }, [bonusTier])
  useEffect(() => { pityStreakRef.current = pityStreak }, [pityStreak])
  const pityReady = pityStreak >= MINEFALL_PITY_LIMIT && clampedBet <= pityMaxBet
  useEffect(() => { pityReadyRef.current = pityReady }, [pityReady])
  useEffect(() => { balanceRef.current = balance }, [balance])
  useEffect(() => { tRef.current = t }, [t])
  useEffect(() => { applySettledRef.current = applySettled }, [applySettled])

  useEffect(() => {
    unmountedRef.current = false
    if (!demo) {
      getMinigameFullState()
        .then((s) => {
          if (unmountedRef.current) return
          setPityStreak(s.minefall_miss_streak)
          setPityMaxBet(s.minefall_pity_max_bet)
        })
        .catch(() => {})
    }
    return () => {
      unmountedRef.current = true
      if (autoTimerRef.current !== null) window.clearTimeout(autoTimerRef.current)
    }
  }, [demo])

  const playSfx = useCallback((kind: 'spin' | 'miss' | 'hit' | 'break' | 'ore' | 'tnt' | 'workbench' | 'arrow' | 'win' | 'wall' | 'slime', rank = 1) => {
    if (mutedRef.current || !soundEnabled()) return
    try {
      const AC = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext
      if (!AC) return
      if (!audioCtxRef.current) audioCtxRef.current = new AC()
      const ctx = audioCtxRef.current
      if (ctx.state === 'suspended') void ctx.resume()
      const now = ctx.currentTime
      const osc = ctx.createOscillator()
      const gain = ctx.createGain()
      osc.connect(gain)
      gain.connect(ctx.destination)

      if (kind === 'spin') {
        osc.type = 'triangle'
        osc.frequency.setValueAtTime(240, now)
        osc.frequency.exponentialRampToValueAtTime(520, now + 0.08)
        gain.gain.setValueAtTime(0.05, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.09)
        osc.start(now)
        osc.stop(now + 0.09)
      } else if (kind === 'miss') {
        osc.type = 'sawtooth'
        osc.frequency.setValueAtTime(175, now)
        osc.frequency.exponentialRampToValueAtTime(92, now + 0.14)
        gain.gain.setValueAtTime(0.06, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.15)
        osc.start(now)
        osc.stop(now + 0.15)
      } else if (kind === 'hit') {
        osc.type = 'square'
        osc.frequency.setValueAtTime(180 + Math.random() * 45, now)
        gain.gain.setValueAtTime(0.03, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.04)
        osc.start(now)
        osc.stop(now + 0.04)
      } else if (kind === 'break') {
        osc.type = 'triangle'
        osc.frequency.setValueAtTime(260, now)
        osc.frequency.exponentialRampToValueAtTime(130, now + 0.06)
        gain.gain.setValueAtTime(0.045, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.065)
        osc.start(now)
        osc.stop(now + 0.065)
      } else if (kind === 'ore') {
        osc.type = 'sine'
        const baseFreq = 520 + rank * 120
        osc.frequency.setValueAtTime(baseFreq, now)
        osc.frequency.exponentialRampToValueAtTime(baseFreq * 1.45, now + 0.12)
        gain.gain.setValueAtTime(0.07, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.14)
        osc.start(now)
        osc.stop(now + 0.14)
      } else if (kind === 'tnt') {
        osc.type = 'sawtooth'
        osc.frequency.setValueAtTime(130, now)
        osc.frequency.exponentialRampToValueAtTime(36, now + 0.28)
        gain.gain.setValueAtTime(0.11, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.3)
        osc.start(now)
        osc.stop(now + 0.3)
      } else if (kind === 'wall') {
        osc.type = 'triangle'
        osc.frequency.setValueAtTime(310, now)
        osc.frequency.exponentialRampToValueAtTime(175, now + 0.055)
        gain.gain.setValueAtTime(0.035, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.06)
        osc.start(now)
        osc.stop(now + 0.06)
      } else if (kind === 'slime') {
        osc.type = 'sine'
        osc.frequency.setValueAtTime(185, now)
        osc.frequency.exponentialRampToValueAtTime(520, now + 0.12)
        gain.gain.setValueAtTime(0.055, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.13)
        osc.start(now)
        osc.stop(now + 0.13)
      } else if (kind === 'workbench' || kind === 'arrow') {
        osc.type = 'triangle'
        osc.frequency.setValueAtTime(440, now)
        osc.frequency.setValueAtTime(660, now + 0.07)
        osc.frequency.setValueAtTime(880, now + 0.14)
        gain.gain.setValueAtTime(0.08, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.24)
        osc.start(now)
        osc.stop(now + 0.24)
      } else if (kind === 'win') {
        osc.type = 'triangle'
        osc.frequency.setValueAtTime(523, now)
        osc.frequency.setValueAtTime(659, now + 0.08)
        osc.frequency.setValueAtTime(784, now + 0.16)
        osc.frequency.setValueAtTime(1046, now + 0.24)
        gain.gain.setValueAtTime(0.08, now)
        gain.gain.exponentialRampToValueAtTime(0.001, now + 0.4)
        osc.start(now)
        osc.stop(now + 0.4)
      }
    } catch {
      // Never block UI if WebAudio is restricted
    }
  }, [])

  const assets = useMemo(() => {
    const noop = () => {}
    const procedural = buildProceduralSprites()
    const imgs = {
      dirt: loadImg(dirtUrl, noop),
      stone: loadImg(stoneUrl, noop),
      deepslate: loadImg(deepslateUrl, noop),
      copper_ore: loadImg(copperOreUrl, noop),
      redstone_ore: loadImg(redstoneOreUrl, noop),
      gold_ore: loadImg(goldOreUrl, noop),
      diamond_ore: loadImg(diamondOreUrl, noop),
      emerald_ore: loadImg(emeraldOreUrl, noop),
      tnt: loadImg(tntUrl, noop),
      workbench: loadImg(workbenchUrl, noop),
    }
    const picks: Record<PickaxeTier, HTMLImageElement> = {
      wooden: loadImg(woodenPickUrl, noop),
      stone: loadImg(stonePickUrl, noop),
      iron: loadImg(ironPickUrl, noop),
      diamond: loadImg(diamondPickUrl, noop),
    }
    return { procedural, imgs, picks }
  }, [])

  const finishDropImmediately = useCallback(() => {
    const sim = simRef.current
    const round = activeRoundRef.current
    if (!sim || !round) return
    while (!sim.done) {
      stepMinefallTick(sim)
    }
    setLiveMultiplierX100(round.multiplier_x100)
    if (round.payout > 0) playSfx('win')
    setPhase('result')
  }, [playSfx])

  const triggerPlay = useCallback(async (overrideBonusTier?: PickaxeTier | null) => {
    if (busy || phaseRef.current !== 'idle' && phaseRef.current !== 'result' && phaseRef.current !== 'miss') return
    const modeTier = overrideBonusTier !== undefined ? overrideBonusTier : bonusTierRef.current
    const cost = modeTier
      ? bonusBuyCost(clampedBet, minefallBuyMultiplierX100(rules.minefall, modeTier))
      : clampedBet
    if (cost <= 0 || cost > balanceRef.current) {
      setAutoRemaining(0)
      return
    }

    setError('')
    setBusy(true)
    setLiveMultiplierX100(0)
    setShowBonusModal(false)
    setShowAutoMenu(false)

    const clientId = clientIdRef.current ?? newClientId()
    clientIdRef.current = clientId

    const reducedMotion = typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches

    try {
      const round = demo
        ? demoPlayMinefall(
            rules,
            clampedBet,
            modeTier ? 'bonus_buy' : 'spin',
            modeTier ?? undefined,
            balanceRef.current,
            pityStreakRef.current,
          )
        : await playMinefall({
            uuid: payer.uuid,
            bet: clampedBet,
            mode: modeTier ? 'bonus_buy' : 'spin',
            bonus_pickaxe: modeTier ?? undefined,
            client_id: clientId,
            economy_level: rules.economy.level,
          })
      clientIdRef.current = null
      if (unmountedRef.current) return

      activeRoundRef.current = round
      setActiveRound(round)
      setPityStreak(round.pity_streak)
      if (round.reel_outcome === 'cross') {
        const firstMiss = pityStreakRef.current === 0
        setPityMaxBet((prev) => (firstMiss ? round.base_bet : Math.min(prev, round.base_bet)))
      }
      pendingSettlementRef.current = { balance: round.balance, payerUuid: payer.uuid, bankCoins }
      setHistory((prev) => [round, ...prev].slice(0, 12))

      particlesRef.current = []
      popupsRef.current = []
      pickAngleRef.current = 0
      pickSpinVelRef.current = 0
      shakeRef.current = 0

      if (round.reel_outcome === 'cross') {
        reelOutcomeRef.current = 'cross'
        if (reducedMotion) {
          const pending = pendingSettlementRef.current
          if (pending) {
            pendingSettlementRef.current = null
            if (demo) { onDemoBalanceChange?.(pending.balance) } else { applySettled(pending.balance, pending.payerUuid, pending.bankCoins); invalidateServerData('stats') }
          }
          playSfx('miss')
          setPhase('miss')
          missTimerRef.current = 200
        } else {
          playSfx('spin')
          spinTimerRef.current = turboRef.current ? 280 : 640
          spinVelRef.current = 18
          setPhase('spinning')
        }
      } else {
        const sim = createMinefallSim(round.reel_outcome, round.seed)
        simRef.current = sim
        reelOutcomeRef.current = round.reel_outcome
        if (reducedMotion) {
          while (!sim.done) stepMinefallTick(sim)
          previewGridRef.current = sim.grid
          setLiveMultiplierX100(round.multiplier_x100)
          const pending = pendingSettlementRef.current
          if (pending) {
            pendingSettlementRef.current = null
            if (demo) { onDemoBalanceChange?.(pending.balance) } else { applySettled(pending.balance, pending.payerUuid, pending.bankCoins); invalidateServerData('stats') }
          }
          if (round.payout > 0) playSfx('win')
          setPhase('result')
        } else if (round.mode === 'bonus_buy') {
          previewGridRef.current = sim.grid
          cameraYRef.current = 0
          playSfx('spin')
          setPhase('dropping')
        } else {
          playSfx('spin')
          spinTimerRef.current = turboRef.current ? 300 : 720
          spinVelRef.current = 20
          setPhase('spinning')
        }
      }
    } catch (failure) {
      if (unmountedRef.current) return
      setAutoRemaining(0)
      if (failure instanceof ApiError && failure.status === 412) {
        window.dispatchEvent(new Event('economy-policy-changed'))
        clientIdRef.current = null
      } else if (failure instanceof ApiError && failure.status !== 0) {
        clientIdRef.current = null
      }
      setError(minigameFailure(failure instanceof ApiError ? failure.status : 0, locale).message)
    } finally {
      if (!unmountedRef.current) setBusy(false)
    }
  }, [applySettled, bankCoins, busy, clampedBet, demo, locale, onDemoBalanceChange, payer.uuid, playSfx, rules])

  // Auto-spin scheduler
  useEffect(() => {
    if (autoRemaining === 0 || busy) return
    if (phase === 'idle' || phase === 'result' || phase === 'miss') {
      const delay = phase === 'idle' ? 120 : turbo ? 260 : 680
      autoTimerRef.current = window.setTimeout(() => {
        if (unmountedRef.current) return
        if (!canAffordRound) {
          setAutoRemaining(0)
          return
        }
        setAutoRemaining((prev) => (prev > 0 ? prev - 1 : prev))
        void triggerPlay()
      }, delay)
      return () => {
        if (autoTimerRef.current !== null) window.clearTimeout(autoTimerRef.current)
      }
    }
  }, [autoRemaining, busy, canAffordRound, phase, triggerPlay, turbo])

  // Main 60fps Canvas Render & Physics Loop
  useEffect(() => {
    let rafId = 0
    let lastTs = performance.now()
    let accumulator = 0

    const drawBlock = (ctx: CanvasRenderingContext2D, block: BlockType, x: number, y: number, r: number, c: number, sim: MinefallSimState | null) => {
      if (block === 'air') return
      let src: HTMLImageElement | HTMLCanvasElement = assets.imgs.stone
      if (block === 'grass_dirt') src = assets.procedural.grassDirt
      else if (block === 'dirt') src = assets.imgs.dirt
      else if (block === 'stone') src = assets.imgs.stone
      else if (block === 'deepslate') src = assets.imgs.deepslate
      else if (block === 'copper_ore') src = assets.imgs.copper_ore
      else if (block === 'redstone_ore') src = assets.imgs.redstone_ore
      else if (block === 'gold_ore') src = assets.imgs.gold_ore
      else if (block === 'diamond_ore') src = assets.imgs.diamond_ore
      else if (block === 'emerald_ore') src = assets.imgs.emerald_ore
      else if (block === 'tnt') src = assets.imgs.tnt
      else if (block === 'workbench') src = assets.imgs.workbench
      else if (block === 'slime') src = assets.procedural.slime
      else if (block === 'upgrade_arrow') src = assets.procedural.upgradeArrow

      if (src instanceof HTMLImageElement && !src.complete) {
        ctx.fillStyle = colorForBlock(block)
        ctx.fillRect(x, y, TILE, TILE)
      } else {
        ctx.drawImage(src, x, y, TILE, TILE)
      }

      if (sim) {
        const maxHp = BLOCK_CONFIGS[block].hp
        const curHp = sim.hpGrid[r][c]
        if (maxHp > 1 && curHp > 0 && curHp < maxHp) {
          const dmgRatio = 1 - curHp / maxHp
          const stage = Math.min(3, Math.floor(dmgRatio * 4))
          ctx.drawImage(assets.procedural.cracks[stage], x, y, TILE, TILE)
        }
      }
    }

    const spawnParticles = (wx: number, wy: number, color: string, count: number, kind: 'chip' | 'spark' | 'ring' = 'chip') => {
      const list = particlesRef.current
      if (list.length > 220) list.splice(0, list.length - 160)
      if (kind === 'ring') {
        list.push({ x: wx, y: wy, vx: 0, vy: 0, size: 12, color, life: 0, maxLife: 22, kind: 'ring' })
        return
      }
      for (let i = 0; i < count; i += 1) {
        const ang = Math.random() * Math.PI * 2
        const spd = (kind === 'spark' ? 2.4 : 1.4) + Math.random() * 3.5
        list.push({
          x: wx,
          y: wy,
          vx: Math.cos(ang) * spd,
          vy: Math.sin(ang) * spd - 1.5,
          size: kind === 'spark' ? 4 : 4 + Math.random() * 4,
          color,
          life: 0,
          maxLife: 24 + Math.random() * 14,
          kind,
        })
      }
    }

    const frame = (now: number) => {
      const dtMs = Math.min(50, Math.max(0, now - lastTs))
      const dtScale = dtMs / (1000 / 60)
      lastTs = now

      const curPhase = phaseRef.current
      const sim = simRef.current

      // Nothing to draw while the window is closed; a paid drop still runs to its end.
      const roundRunning = curPhase === 'spinning' || curPhase === 'dropping' || curPhase === 'miss'
      if (!roundRunning && canvasRef.current?.closest('[hidden]')) {
        rafId = requestAnimationFrame(frame)
        return
      }

      if (curPhase !== 'dropping') {
        accumulator = 0
      }

      // Update phase timers & physics
      if (curPhase === 'spinning') {
        spinOffsetRef.current += spinVelRef.current * dtScale
        spinTimerRef.current -= dtMs
        if (spinTimerRef.current <= 0) {
          if (reelOutcomeRef.current === 'cross') {
            const pending = pendingSettlementRef.current
            if (pending) {
              pendingSettlementRef.current = null
              applySettledRef.current(pending.balance, pending.payerUuid, pending.bankCoins)
              invalidateServerData('stats')
            }
            playSfx('miss')
            missTimerRef.current = turboRef.current ? 300 : 620
            setPhase('miss')
          } else {
            if (simRef.current) previewGridRef.current = simRef.current.grid
            cameraYRef.current = 0
            setPhase('dropping')
          }
        }
      } else if (curPhase === 'miss') {
        missTimerRef.current -= dtMs
        if (missTimerRef.current <= 0) {
          setPhase('idle')
        }
      } else if (curPhase === 'dropping' && sim) {
        const stepMs = 1000 / 60
        accumulator += dtMs * (turboRef.current ? 2.25 : 1)
        let steps = 0
        while (accumulator >= stepMs && !sim.done && steps < 6) {
          accumulator -= stepMs
          steps += 1
          const events = stepMinefallTick(sim)
          for (const ev of events) {
            if (ev.type === 'hit') {
              playSfx('hit')
              pickSpinVelRef.current = minefallCollisionImpulse(pickSpinVelRef.current, sim.vx, 0.038)
              const px = SHAFT_LEFT + (ev.col + 0.5) * TILE
              const py = SURFACE_Y + (ev.row + 0.5) * TILE
              spawnParticles(px, py, colorForBlock(ev.block), 3)
            } else if (ev.type === 'break') {
              playSfx('break')
              const px = SHAFT_LEFT + (ev.col + 0.5) * TILE
              const py = SURFACE_Y + (ev.row + 0.5) * TILE
              spawnParticles(px, py, colorForBlock(ev.block), 7)
            } else if (ev.type === 'ore') {
              const rank = ev.block === 'emerald_ore' ? 5 : ev.block === 'diamond_ore' ? 4 : ev.block === 'gold_ore' ? 3 : ev.block === 'redstone_ore' ? 2 : 1
              playSfx('ore', rank)
              const px = SHAFT_LEFT + (ev.col + 0.5) * TILE
              const py = SURFACE_Y + ev.row * TILE
              popupsRef.current.push({
                x: px,
                y: py,
                vy: -1.1,
                text: `+${(ev.boostX100 / 100).toFixed(2)}x`,
                color: ev.block === 'emerald_ore' ? '#4ade80' : ev.block === 'diamond_ore' ? '#38bdf8' : ev.block === 'gold_ore' ? '#fde047' : '#f87171',
                life: 0,
                maxLife: 48,
              })
              setLiveMultiplierX100(sim.multiplierX100)
            } else if (ev.type === 'tnt') {
              playSfx('tnt')
              shakeRef.current = 12
              pickSpinVelRef.current = minefallCollisionImpulse(pickSpinVelRef.current, sim.vx, 0.08)
              const px = SHAFT_LEFT + (ev.col + 0.5) * TILE
              const py = SURFACE_Y + (ev.row + 0.5) * TILE
              spawnParticles(px, py, '#fb923c', 1, 'ring')
              spawnParticles(px, py, '#fde047', 16, 'spark')
              popupsRef.current.push({ x: px, y: py - 10, vy: -1.3, text: tRef.current('games.minefall.canvas.boom'), color: '#fb923c', life: 0, maxLife: 40 })
            } else if (ev.type === 'wall') {
              playSfx('wall')
              pickSpinVelRef.current = minefallCollisionImpulse(pickSpinVelRef.current, sim.vx, 0.055)
              const px = SHAFT_LEFT + (ev.x / 1000) * TILE
              const py = SURFACE_Y + (ev.y / 1000) * TILE
              spawnParticles(px, py, '#cbd5e1', 6, 'spark')
            } else if (ev.type === 'slime') {
              playSfx('slime')
              pickSpinVelRef.current = minefallCollisionImpulse(pickSpinVelRef.current, sim.vx, 0.055)
              const px = SHAFT_LEFT + (ev.col + 0.5) * TILE
              const py = SURFACE_Y + (ev.row + 0.5) * TILE
              spawnParticles(px, py, '#73e24b', 1, 'ring')
              spawnParticles(px, py, '#97f66f', 10, 'chip')
            } else if (ev.type === 'workbench') {
              playSfx('workbench')
              const px = SHAFT_LEFT + (ev.col + 0.5) * TILE
              const py = SURFACE_Y + ev.row * TILE
              popupsRef.current.push({
                x: px,
                y: py,
                vy: -1.0,
                text: `${tRef.current(`games.minefall.pickaxeShort.${ev.nextPickaxe}`)} +${ev.restoredHp} HP`,
                color: '#a3e635',
                life: 0,
                maxLife: 55,
              })
            } else if (ev.type === 'arrow') {
              playSfx('arrow')
              const px = SHAFT_LEFT + (ev.col + 0.5) * TILE
              const py = SURFACE_Y + ev.row * TILE
              popupsRef.current.push({
                x: px,
                y: py,
                vy: -1.1,
                text: tRef.current('games.minefall.canvas.enlarge', { scale: (ev.scaleX100 / 100).toFixed(1) }),
                color: '#38bdf8',
                life: 0,
                maxLife: 50,
              })
            } else if (ev.type === 'shatter') {
              const px = SHAFT_LEFT + (ev.x / 1000) * TILE
              const py = SURFACE_Y + (ev.y / 1000) * TILE
              spawnParticles(px, py, '#e2e8f0', 18, 'spark')
              const pending = pendingSettlementRef.current
              if (pending) {
                pendingSettlementRef.current = null
                applySettledRef.current(pending.balance, pending.payerUuid, pending.bankCoins)
                invalidateServerData('stats')
              }
              if ((activeRoundRef.current?.payout ?? 0) > 0) playSfx('win')
              setLiveMultiplierX100(sim.multiplierX100)
              setPhase('result')
            }
          }
        }
        if (!sim.done) {
          const { angleDelta, nextSpinVel } = minefallCollisionSpinStep(
            pickSpinVelRef.current,
            dtMs,
            turboRef.current,
          )
          pickAngleRef.current += angleDelta
          pickSpinVelRef.current = nextSpinVel
        }
      }

      // Smooth camera tracking
      const targetCam = sim && (curPhase === 'dropping' || curPhase === 'result')
        ? Math.max(0, (sim.y / 1000) * TILE - 120)
        : 0
      const camAlpha = 1 - Math.pow(1 - 0.22, dtScale)
      cameraYRef.current += (targetCam - cameraYRef.current) * camAlpha
      if (shakeRef.current > 0) shakeRef.current = Math.max(0, shakeRef.current - 0.85 * dtScale)

      // Update particles & floating popups
      particlesRef.current = particlesRef.current.filter((p) => {
        p.life += dtScale
        p.x += p.vx * dtScale
        p.y += p.vy * dtScale
        if (p.kind !== 'ring') p.vy += 0.18 * dtScale
        else p.size += 5.5 * dtScale
        return p.life < p.maxLife
      })
      popupsRef.current = popupsRef.current.filter((t) => {
        t.life += dtScale
        t.y += t.vy * dtScale
        return t.life < t.maxLife
      })

      // Render canvas
      const canvas = canvasRef.current
      if (canvas) {
        const ctx = canvas.getContext('2d')
        if (ctx) {
          ctx.imageSmoothingEnabled = false
          const camY = cameraYRef.current
          const shakeX = shakeRef.current > 0 ? (Math.random() - 0.5) * shakeRef.current : 0
          const shakeY = shakeRef.current > 0 ? (Math.random() - 0.5) * shakeRef.current : 0

          ctx.save()
          ctx.translate(shakeX, shakeY)

          // 1. Frutiger Aero luminous sky + deep ocean cavern backdrop
          const depthRatio = Math.min(1, camY / 900)
          const skyGrad = ctx.createLinearGradient(0, 0, 0, CANVAS_H)
          if (depthRatio < 0.7) {
            skyGrad.addColorStop(0, '#1689e6')
            skyGrad.addColorStop(0.5, '#59c7ff')
            skyGrad.addColorStop(0.76, '#bceeff')
            skyGrad.addColorStop(0.88, '#4fa96a')
            skyGrad.addColorStop(1, '#123047')
          } else {
            skyGrad.addColorStop(0, '#102a40')
            skyGrad.addColorStop(1, '#081826')
          }
          ctx.fillStyle = skyGrad
          ctx.fillRect(0, 0, CANVAS_W, CANVAS_H)

          // Scenery: diagonal Aero sunbeams, drifting glossy bubbles & floating alpine islands
          if (camY < 560) {
            ctx.save()
            const parallax = -camY * 0.35
            ctx.translate(0, parallax)

            // Diagonal Aero light beams
            ctx.fillStyle = 'rgba(255, 255, 255, 0.14)'
            ctx.beginPath()
            ctx.moveTo(640, -40)
            ctx.lineTo(760, -40)
            ctx.lineTo(540, 280)
            ctx.lineTo(440, 280)
            ctx.closePath()
            ctx.fill()

            ctx.beginPath()
            ctx.moveTo(520, -40)
            ctx.lineTo(580, -40)
            ctx.lineTo(390, 260)
            ctx.lineTo(340, 260)
            ctx.closePath()
            ctx.fill()

            // Soft rounded Aero clouds
            ctx.fillStyle = 'rgba(250, 254, 255, 0.86)'
            ctx.beginPath()
            ctx.roundRect(42, 50, 96, 20, 10)
            ctx.roundRect(58, 38, 56, 20, 10)
            ctx.roundRect(704, 66, 112, 22, 11)
            ctx.roundRect(724, 52, 66, 22, 11)
            ctx.fill()

            // Floating glossy Frutiger Aero bubbles
            const bubbleSeeds = [
              { bx: 175, by: 72, r: 16, spd: 0.0014 },
              { bx: 215, by: 162, r: 10, spd: 0.0019 },
              { bx: 682, by: 146, r: 14, spd: 0.0016 },
              { bx: 790, by: 46, r: 9, spd: 0.0021 },
            ]
            for (const b of bubbleSeeds) {
              const driftY = b.by + Math.sin(now * b.spd + b.bx) * 6
              const grad = ctx.createRadialGradient(b.bx - b.r * 0.3, driftY - b.r * 0.35, b.r * 0.1, b.bx, driftY, b.r)
              grad.addColorStop(0, 'rgba(255, 255, 255, 0.72)')
              grad.addColorStop(0.55, 'rgba(130, 232, 255, 0.25)')
              grad.addColorStop(1, 'rgba(255, 255, 255, 0.65)')
              ctx.beginPath()
              ctx.arc(b.bx, driftY, b.r, 0, Math.PI * 2)
              ctx.fillStyle = grad
              ctx.fill()
              ctx.lineWidth = 1.2
              ctx.strokeStyle = 'rgba(255, 255, 255, 0.85)'
              ctx.stroke()
            }

            // Floating mini-island on left & right
            ctx.fillStyle = '#6f4c31'
            ctx.fillRect(58, 145, 76, 16)
            ctx.fillStyle = '#5ab83a'
            ctx.fillRect(54, 138, 84, 9)
            ctx.fillStyle = '#734d2c'
            ctx.fillRect(92, 114, 8, 24)
            ctx.fillStyle = '#328b29'
            ctx.fillRect(78, 96, 36, 20)

            ctx.fillStyle = '#6f4c31'
            ctx.fillRect(735, 132, 68, 14)
            ctx.fillStyle = '#5ab83a'
            ctx.fillRect(731, 126, 76, 8)
            ctx.fillStyle = '#734d2c'
            ctx.fillRect(764, 104, 8, 22)
            ctx.fillStyle = '#328b29'
            ctx.fillRect(750, 88, 34, 18)

            // Distant pine hill ridges behind shaft sides
            ctx.fillStyle = '#34897c'
            ctx.beginPath()
            ctx.moveTo(0, 290)
            ctx.lineTo(130, 195)
            ctx.lineTo(260, 270)
            ctx.lineTo(620, 270)
            ctx.lineTo(760, 190)
            ctx.lineTo(CANVAS_W, 275)
            ctx.lineTo(CANVAS_W, 640)
            ctx.lineTo(0, 640)
            ctx.closePath()
            ctx.fill()

            // Side alpine grass banks strictly outside the stone-brick walls so mined tiles reveal open sky & hills
            const leftBankW = SHAFT_LEFT - TILE
            const rightBankX = SHAFT_LEFT + SHAFT_TILES_W + TILE
            ctx.fillStyle = '#489d3b'
            ctx.fillRect(0, SURFACE_Y, leftBankW, 24)
            ctx.fillRect(rightBankX, SURFACE_Y, CANVAS_W - rightBankX, 24)
            ctx.fillStyle = '#60c14b'
            ctx.fillRect(0, SURFACE_Y, leftBankW, 6)
            ctx.fillRect(rightBankX, SURFACE_Y, CANVAS_W - rightBankX, 6)
            const bankGrad = ctx.createLinearGradient(0, SURFACE_Y + 24, 0, SURFACE_Y + 420)
            bankGrad.addColorStop(0, '#274052')
            bankGrad.addColorStop(0.35, '#1b2f3f')
            bankGrad.addColorStop(1, '#0e1d29')
            ctx.fillStyle = bankGrad
            ctx.fillRect(0, SURFACE_Y + 24, leftBankW, 420)
            ctx.fillRect(rightBankX, SURFACE_Y + 24, CANVAS_W - rightBankX, 420)
            // Subtle strata lines for texture
            ctx.fillStyle = 'rgba(130, 210, 240, 0.05)'
            for (let sy = SURFACE_Y + 56; sy < SURFACE_Y + 400; sy += 44) {
              ctx.fillRect(0, sy, leftBankW, 2)
              ctx.fillRect(rightBankX, sy, CANVAS_W - rightBankX, 2)
            }
            ctx.restore()
          } else {
            ctx.fillStyle = '#091826'
            ctx.fillRect(0, 0, CANVAS_W, CANVAS_H)
          }

          // 2. Subtle depth cavern wash only deep underground so upper tunnel reveals bright sky/mountains
          if (camY > 180) {
            const cavernAlpha = Math.min(0.68, (camY - 180) / 700)
            ctx.fillStyle = `rgba(11, 28, 44, ${cavernAlpha.toFixed(3)})`
            ctx.fillRect(SHAFT_LEFT, Math.max(0, SURFACE_Y - camY), SHAFT_TILES_W, CANVAS_H + 120)
          }

          const visibleGrid = (curPhase === 'dropping' || curPhase === 'result') && sim ? sim.grid : previewGridRef.current
          const firstRow = Math.max(0, Math.floor((camY - SURFACE_Y) / TILE) - 1)
          const lastRow = Math.min(MINEFALL_ROWS - 1, Math.ceil((camY + CANVAS_H - SURFACE_Y) / TILE) + 1)

          for (let r = firstRow; r <= lastRow; r += 1) {
            const sy = SURFACE_Y + r * TILE - camY
            // Left and right stone brick walls
            ctx.drawImage(assets.procedural.stoneBricks, SHAFT_LEFT - TILE, sy, TILE, TILE)
            ctx.drawImage(assets.procedural.stoneBricks, SHAFT_LEFT + SHAFT_TILES_W, sy, TILE, TILE)
            for (let c = 0; c < MINEFALL_COLS; c += 1) {
              drawBlock(ctx, visibleGrid[r][c], SHAFT_LEFT + c * TILE, sy, r, c, sim)
            }
          }

          // Subtle depth elevation label along right wall
          ctx.fillStyle = 'rgba(255, 255, 255, 0.45)'
          ctx.font = 'bold 11px monospace'
          for (let mark = 10; mark < MINEFALL_ROWS; mark += 10) {
            const my = SURFACE_Y + mark * TILE - camY + 15
            if (my > 20 && my < CANVAS_H - 70) {
              ctx.fillText(`-${mark}${tRef.current('games.minefall.canvas.depthUnit')}`, SHAFT_LEFT + SHAFT_TILES_W + TILE + 8, my)
            }
          }

          // 3. Crystal Aero circular reel above row 0 when idle / spinning / miss
          const reelY = SURFACE_Y - 102 - camY + (curPhase === 'idle' ? Math.sin(now * 0.003) * 3 : 0)
          if (reelY > -90 && (curPhase === 'idle' || curPhase === 'spinning' || curPhase === 'miss')) {
            const cx = CANVAS_W / 2
            const cy = reelY
            const radius = 58

            // Outer translucent Aqua/Moss crystal rim
            ctx.save()
            ctx.beginPath()
            ctx.arc(cx, cy, radius + 9, 0, Math.PI * 2)
            const bezelGrad = ctx.createLinearGradient(cx, cy - radius - 9, cx, cy + radius + 9)
            bezelGrad.addColorStop(0, '#9cf0ff')
            bezelGrad.addColorStop(0.48, '#2898c8')
            bezelGrad.addColorStop(0.52, '#135f86')
            bezelGrad.addColorStop(1, '#36b5d8')
            ctx.fillStyle = bezelGrad
            ctx.fill()
            ctx.lineWidth = 2.5
            ctx.strokeStyle = 'rgba(255, 255, 255, 0.85)'
            ctx.stroke()

            // Deep Aero ocean glass drum interior
            ctx.beginPath()
            ctx.arc(cx, cy, radius, 0, Math.PI * 2)
            ctx.fillStyle = curPhase === 'miss' ? '#4a141d' : '#0c273c'
            ctx.fill()
            ctx.clip()

            if (curPhase === 'spinning') {
              const slotSpacing = 74
              const scroll = spinOffsetRef.current
              const totalLen = REEL_STRIP.length * slotSpacing
              for (let i = -2; i <= 2; i += 1) {
                const idx = (((Math.floor(scroll / slotSpacing) + i) % REEL_STRIP.length) + REEL_STRIP.length) % REEL_STRIP.length
                const offset = (scroll % slotSpacing) - i * slotSpacing
                const iy = cy + offset - 26
                const sym = REEL_STRIP[idx]
                if (sym === 'cross') {
                  ctx.drawImage(assets.procedural.cross, cx - 24, iy + 2, 48, 48)
                } else {
                  const pImg = assets.picks[sym]
                  if (pImg.complete) ctx.drawImage(pImg, cx - 26, iy, 52, 52)
                }
              }
              void totalLen
            } else {
              const showOutcome: ReelOutcome =
                curPhase === 'miss'
                  ? 'cross'
                  : bonusTierRef.current
                    ? bonusTierRef.current
                    : pityReadyRef.current
                      ? 'wooden'
                      : 'cross'

              if (showOutcome === 'cross') {
                ctx.drawImage(assets.procedural.cross, cx - 26, cy - 26, 52, 52)
              } else {
                const pImg = assets.picks[showOutcome]
                if (pImg.complete) ctx.drawImage(pImg, cx - 28, cy - 28, 56, 56)
              }
            }

            // Glossy Aero upper glass dome specular highlight
            const glossGrad = ctx.createLinearGradient(cx, cy - radius, cx, cy + 4)
            glossGrad.addColorStop(0, 'rgba(255, 255, 255, 0.42)')
            glossGrad.addColorStop(1, 'rgba(255, 255, 255, 0.03)')
            ctx.beginPath()
            ctx.ellipse(cx, cy - radius * 0.42, radius * 0.82, radius * 0.45, 0, 0, Math.PI * 2)
            ctx.fillStyle = glossGrad
            ctx.fill()
            ctx.restore()

            // Side green triangles & top/bottom red chevrons (signature reel framing)
            ctx.fillStyle = '#5ee048'
            ctx.beginPath()
            ctx.moveTo(cx - radius - 2, cy - 10)
            ctx.lineTo(cx - radius + 12, cy)
            ctx.lineTo(cx - radius - 2, cy + 10)
            ctx.fill()

            ctx.beginPath()
            ctx.moveTo(cx + radius + 2, cy - 10)
            ctx.lineTo(cx + radius - 12, cy)
            ctx.lineTo(cx + radius + 2, cy + 10)
            ctx.fill()

            ctx.fillStyle = '#ef4444'
            ctx.beginPath()
            ctx.moveTo(cx - 10, cy - radius - 4)
            ctx.lineTo(cx + 10, cy - radius - 4)
            ctx.lineTo(cx, cy - radius + 9)
            ctx.fill()

            ctx.beginPath()
            ctx.moveTo(cx - 10, cy + radius + 4)
            ctx.lineTo(cx + 10, cy + radius + 4)
            ctx.lineTo(cx, cy + radius - 9)
            ctx.fill()

            if (curPhase === 'idle' && pityReadyRef.current && !bonusTierRef.current) {
              ctx.fillStyle = '#22c55e'
              ctx.beginPath()
              ctx.roundRect(cx - 64, cy + radius + 12, 128, 22, 11)
              ctx.fill()
              ctx.strokeStyle = 'rgba(255, 255, 255, 0.8)'
              ctx.lineWidth = 1.5
              ctx.stroke()
              ctx.fillStyle = '#ffffff'
              ctx.font = 'bold 11px sans-serif'
              ctx.textAlign = 'center'
              ctx.fillText(tRef.current('games.minefall.canvas.guaranteed'), cx, cy + radius + 27)
              ctx.textAlign = 'start'
            }
          }

          // 4. Falling Pickaxe + floating heart/HP readout
          if (sim && (curPhase === 'dropping' || (curPhase === 'result' && sim.hp > 0))) {
            const px = SHAFT_LEFT + (sim.x / 1000) * TILE
            const py = SURFACE_Y + (sim.y / 1000) * TILE - camY
            const scale = sim.scaleX100 / 100
            const drawSize = TILE * 1.96 * scale

            if (scale > 1.01) {
              ctx.save()
              ctx.beginPath()
              ctx.arc(px, py, drawSize * 0.62, 0, Math.PI * 2)
              ctx.strokeStyle = 'rgba(56, 189, 248, 0.72)'
              ctx.lineWidth = 3
              ctx.stroke()
              ctx.restore()
            }

            ctx.save()
            ctx.translate(px, py)
            ctx.rotate(pickAngleRef.current)
            const pImg = assets.picks[sim.pickaxe]
            if (pImg.complete) {
              ctx.drawImage(pImg, -drawSize / 2, -drawSize / 2, drawSize, drawSize)
            }
            ctx.restore()

            // Crisp floating red pixel heart + HP right above pickaxe
            const label = `${Math.max(0, sim.hp)}/${sim.maxHp}`
            ctx.font = 'bold 13px monospace'
            const tw = ctx.measureText(label).width
            const labelY = Math.max(22, py - drawSize / 2 - 14)
            const totalW = 16 + tw
            ctx.drawImage(assets.procedural.heart, Math.round(px - totalW / 2), Math.round(labelY - 11), 13, 12)
            ctx.lineWidth = 3
            ctx.strokeStyle = 'rgba(0, 0, 0, 0.85)'
            ctx.strokeText(label, px - totalW / 2 + 16, labelY)
            ctx.fillStyle = '#ffffff'
            ctx.fillText(label, px - totalW / 2 + 16, labelY)
          }

          // 5. Particles & floating ore popups (world-space adjusted by camY)
          for (const p of particlesRef.current) {
            const alpha = Math.max(0, 1 - p.life / p.maxLife)
            const sy = p.y - camY
            ctx.save()
            ctx.globalAlpha = alpha
            if (p.kind === 'ring') {
              ctx.beginPath()
              ctx.arc(p.x, sy, p.size, 0, Math.PI * 2)
              ctx.strokeStyle = p.color
              ctx.lineWidth = 4
              ctx.stroke()
            } else {
              ctx.fillStyle = p.color
              ctx.fillRect(p.x - p.size / 2, sy - p.size / 2, p.size, p.size)
            }
            ctx.restore()
          }

          for (const ft of popupsRef.current) {
            const alpha = Math.max(0, 1 - ft.life / ft.maxLife)
            const sy = ft.y - camY
            ctx.save()
            ctx.globalAlpha = alpha
            ctx.font = 'bold 14px monospace'
            ctx.textAlign = 'center'
            ctx.lineWidth = 3
            ctx.strokeStyle = 'rgba(0, 0, 0, 0.85)'
            ctx.strokeText(ft.text, ft.x, sy)
            ctx.fillStyle = ft.color
            ctx.fillText(ft.text, ft.x, sy)
            ctx.restore()
          }

          ctx.restore()
        }
      }

      rafId = requestAnimationFrame(frame)
    }

    rafId = requestAnimationFrame(frame)
    return () => cancelAnimationFrame(rafId)
  }, [assets, playSfx])

  const isActionBusy = busy || phase === 'spinning' || phase === 'dropping'
  const currentDepth = activeRound ? activeRound.max_depth : 0
  const displayedMult = phase === 'dropping' ? liveMultiplierX100 : (phase === 'result' && activeRound ? activeRound.multiplier_x100 : 100)
  const cheapestBonusCost = Math.min(...TIERS.map((tier) => bonusBuyCost(clampedBet, minefallBuyMultiplierX100(mfRules, tier))))

  return (
    <div className="minigame-workspace minefall-workspace">
      <div className="window-toolbar minefall-toolbar">
        <button className="btn btn-back" onClick={onBack}>{t('games.allMinigamesBtn')}</button>
        <div className="minefall-toolbar-title">
          <strong>{t('games.minefall.title')}</strong>
          <span className="game-risk-badge is-low">{locale === 'en' ? 'Low risk' : 'Низкий риск'}</span>
        </div>
        <div className="minefall-top-right">
          <div className={`aero-badge ${pityReady ? 'minefall-pity-ready' : ''}`} data-tone={pityReady ? 'ok' : 'info'}>
            <span>{t('games.minefall.pityStreak')}</span>
            <strong className="tabular-nums">{pityStreak} / {MINEFALL_PITY_LIMIT}</strong>
          </div>
          <div className="games-pocket-wrap">
            <span className="muted">{locale === 'en' ? 'Pocket:' : 'Карман:'}</span>
            <PayerSelect payer={payer} accounts={accounts} onChoose={onChoosePayer} />
          </div>
        </div>
      </div>

      {notices}
      {error ? <p className="field-error" role="alert">{error}</p> : null}

      <div className="minefall-cabinet">
        <canvas
          ref={canvasRef}
          width={CANVAS_W}
          height={CANVAS_H}
          className="minefall-canvas"
          aria-label={t('games.minefall.canvasAria')}
        />

        {/* Compact side HUD rails filling the dark shaft margins */}
        <aside className="minefall-side-rail is-left" aria-hidden="true">
          <div className="minefall-rail-stat">
            <span>{locale === 'en' ? 'Depth' : 'Глубина'}</span>
            <strong className="tabular-nums">{currentDepth}m</strong>
          </div>
          <div className="minefall-rail-stat">
            <span>{locale === 'en' ? 'Mult' : 'Множ.'}</span>
            <strong className="tabular-nums">{formatMultiplier(displayedMult)}</strong>
          </div>
        </aside>

        {/* Result Win/End Plaque */}
        {phase === 'result' && activeRound ? (
          <div className="minefall-win-plaque" role="status">
            <span className="minefall-plaque-title">
              {activeRound.payout > 0 ? t('games.minefall.plaqueWin') : t('games.minefall.plaqueLoss')}
            </span>
            <strong className={`minefall-plaque-amount tabular-nums ${activeRound.payout > 0 ? 'is-win' : ''}`}>
              {activeRound.payout > 0 ? `+${formatCoinsLabel(activeRound.payout, locale)}` : formatCoinsLabel(0, locale)}
            </strong>
            <span className="minefall-plaque-sub tabular-nums">
              {t('games.minefall.plaqueSub', {
                mult: formatMultiplier(activeRound.multiplier_x100),
                depth: activeRound.max_depth,
                hits: activeRound.hits,
              })}
            </span>
            {Object.keys(activeRound.ores_collected).length > 0 ? (
              <div className="minefall-plaque-ores">
                {Object.entries(activeRound.ores_collected).map(([ore, count]) => (
                  <span key={ore} className="minefall-ore-pill">
                    {ore in BLOCK_CONFIGS ? t(`games.minefall.block.${ore}`) : ore} ×{count}
                  </span>
                ))}
              </div>
            ) : null}
          </div>
        ) : null}

        {/* Bottom HUD Overlay */}
        <div className="minefall-hud-bar">
          <div className="minefall-hud-left">
            <button
              type="button"
              className={`minefall-bonus-btn ${bonusTier ? 'is-armed' : ''}`}
              disabled={isActionBusy}
              title={bonusTier
                ? undefined
                : (locale === 'en'
                  ? `Guaranteed pickaxe from ${formatCoinsLabel(cheapestBonusCost, locale)}`
                  : `Гарантированная кирка от ${formatCoinsLabel(cheapestBonusCost, locale)}`)}
              onClick={() => {
                if (bonusTier) setBonusTier(null)
                else setShowBonusModal(true)
              }}
            >
              {bonusTier
                ? t('games.minefall.bonusDisable', { pickaxe: t(`games.minefall.pickaxeShort.${bonusTier}`) })
                : t('games.minefall.bonusBuyBtn')}
            </button>
            <button
              type="button"
              className="minefall-icon-btn"
              title={t('games.minefall.rulesAria')}
              aria-label={t('games.minefall.rulesAria')}
              onClick={() => setShowRulesModal(true)}
            >
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <circle cx="8" cy="8" r="6.5" stroke="currentColor" strokeWidth="1.5" />
                <path d="M8 7v4.2M8 4.8h.01" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
              </svg>
            </button>
            <button
              type="button"
              className={`minefall-icon-btn ${muted ? 'is-muted' : ''}`}
              title={muted ? t('games.minefall.unmuteAria') : t('games.minefall.muteAria')}
              aria-label={muted ? t('games.minefall.unmuteAria') : t('games.minefall.muteAria')}
              onClick={() => setMuted((m) => !m)}
            >
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <path d="M2.5 6.2h2.6l3.4-2.8v9.2L5.1 9.8H2.5V6.2Z" fill="currentColor" />
                {muted
                  ? <path d="M11 6l3 4M14 6l-3 4" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
                  : <path d="M11.2 5.4a4.2 4.2 0 0 1 0 5.2M13 3.7a6.6 6.6 0 0 1 0 8.6" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />}
              </svg>
            </button>
          </div>

          <div className="minefall-hud-center">
            <div className="minefall-stat-cell">
              <span>{locale === 'en' ? 'WEB BANK' : 'WEB BANK'}</span>
              <strong className="tabular-nums">{formatCoins(balance, locale)}</strong>
            </div>
            <div className="minefall-stat-cell">
              <span>{t('games.minefall.hudWin')}</span>
              <strong className="tabular-nums win-accent">
                {phase === 'dropping' && activeRound
                  ? formatCoins(Math.floor((activeRound.base_bet * liveMultiplierX100) / 100), locale)
                  : phase === 'result' && activeRound
                    ? formatCoins(activeRound.payout, locale)
                    : '0'}
              </strong>
            </div>
            <div className="minefall-stat-cell">
              <span>{bonusTier ? t('games.minefall.hudBuyCost') : t('games.minefall.hudBet')}</span>
              <strong className="tabular-nums">{formatCoins(currentCost, locale)}</strong>
            </div>
          </div>

          <div className="minefall-hud-right">
            <button
              type="button"
              className={`minefall-chip-btn ${turbo ? 'is-active' : ''}`}
              aria-pressed={turbo}
              onClick={() => setTurbo((prev) => !prev)}
            >
              {t('games.minefall.turbo')}
            </button>

            <div className="minefall-auto-wrap">
              {autoRemaining !== 0 ? (
                <button
                  type="button"
                  className="minefall-chip-btn is-stop"
                  onClick={() => setAutoRemaining(0)}
                >
                  {t('games.minefall.stopAuto', { count: autoRemaining === -1 ? '∞' : autoRemaining })}
                </button>
              ) : (
                <button
                  type="button"
                  className="minefall-chip-btn"
                  disabled={isActionBusy || !canAffordRound}
                  onClick={() => setShowAutoMenu((s) => !s)}
                >
                  {t('games.minefall.auto')}
                </button>
              )}
              {showAutoMenu ? (
                <div className="minefall-auto-popover" role="menu">
                  {AUTO_COUNTS.map((cnt) => (
                    <button
                      key={cnt}
                      type="button"
                      className="minefall-auto-opt"
                      onClick={() => {
                        setShowAutoMenu(false)
                        setAutoRemaining(cnt)
                      }}
                    >
                      {cnt === -1 ? '∞' : `${cnt}×`}
                    </button>
                  ))}
                </div>
              ) : null}
            </div>

            <div className="minefall-spin-group">
              <button
                type="button"
                className="minefall-step-btn"
                aria-label={t('games.minefall.decBetAria')}
                disabled={isActionBusy || clampedBet <= rules.min_bet}
                onClick={() => setBet((b) => stepStake(b, -1, rules.min_bet, rules.max_bet, balance))}
              >
                -
              </button>
              {phase === 'dropping' ? (
                <button
                  type="button"
                  className="minefall-spin-btn is-skip"
                  onClick={finishDropImmediately}
                >
                  {t('games.minefall.skip')}
                </button>
              ) : (
                <button
                  type="button"
                  className="minefall-spin-btn"
                  disabled={busy || phase === 'spinning' || !canAffordRound}
                  onClick={() => {
                    if (phase === 'result' || phase === 'miss') setPhase('idle')
                    void triggerPlay()
                  }}
                >
                  {busy ? '…' : bonusTier ? t('games.minefall.drop') : t('games.minefall.spin')}
                </button>
              )}
              <button
                type="button"
                className="minefall-step-btn"
                aria-label={t('games.minefall.incBetAria')}
                disabled={isActionBusy || clampedBet >= (rules.max_bet === null ? Math.floor(balance) : Math.min(rules.max_bet, balance))}
                onClick={() => setBet((b) => stepStake(b, 1, rules.min_bet, rules.max_bet, balance))}
              >
                +
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* Bonus Buy Modal */}
      {showBonusModal ? (
        <div className="aero-modal-backdrop" role="dialog" aria-modal="true" aria-label={t('games.minefall.bonusModalAria')}>
          <div className="aero-modal minefall-modal">
            <div className="aero-card-head">
              <h3>{t('games.minefall.bonusModalTitle')}</h3>
              <button type="button" className="btn btn-sm" onClick={() => setShowBonusModal(false)}>{t('games.minefall.close')}</button>
            </div>
            <p className="subtext" style={{ marginBottom: 12 }}>
              {t('games.minefall.bonusModalDesc', { bet: formatCoinsLabel(clampedBet, locale) })}
            </p>
            <div className="minefall-bonus-grid">
              {TIERS.map((tier) => {
                const cfg = PICKAXE_CONFIGS[tier]
                const buyMultX100 = minefallBuyMultiplierX100(mfRules, tier)
                const cost = bonusBuyCost(clampedBet, buyMultX100)
                const affordable = cost <= balance
                const spriteUrl = tier === 'wooden' ? woodenPickUrl : tier === 'stone' ? stonePickUrl : tier === 'iron' ? ironPickUrl : diamondPickUrl
                const pickLabel = t(`games.minefall.pickaxe.${tier}`)
                return (
                  <button
                    key={tier}
                    type="button"
                    className={`minefall-bonus-card ${bonusTier === tier ? 'active' : ''}`}
                    disabled={!affordable}
                    onClick={() => {
                      setBonusTier(tier)
                      setShowBonusModal(false)
                    }}
                  >
                    <img src={spriteUrl} alt={pickLabel} className="pixelated" />
                    <div className="minefall-bonus-meta">
                      <strong>{pickLabel}</strong>
                      <span className="muted">{t('games.minefall.bonusCardMeta', { hp: cfg.durability, mult: (buyMultX100 / 100).toFixed(2) })}</span>
                    </div>
                    <span className="minefall-bonus-price tabular-nums">{formatCoinsLabel(cost, locale)}</span>
                  </button>
                )
              })}
            </div>
          </div>
        </div>
      ) : null}

      {/* Rules & Paytable Modal */}
      {showRulesModal ? (
        <div className="aero-modal-backdrop" role="dialog" aria-modal="true" aria-label={t('games.minefall.rulesModalAria')}>
          <div className="aero-modal minefall-modal">
            <div className="aero-card-head">
              <h3>{t('games.minefall.rulesModalTitle')}</h3>
              <button type="button" className="btn btn-sm" onClick={() => setShowRulesModal(false)}>{t('games.minefall.close')}</button>
            </div>
            <p className="subtext" style={{ marginBottom: 10 }}>
              {t('games.minefall.rulesModalDesc1', { cols: mfRules.grid_cols, rows: mfRules.grid_rows })}
              <strong>{mfRules.pity_limit}</strong>
              {t('games.minefall.rulesModalDesc2')}
            </p>
            <div className="aero-grid-2">
              <div className="aero-card">
                <h4 className="section-title">{t('games.minefall.oresRewardsTitle')}</h4>
                <ul className="minefall-paytable-list">
                  {(['copper_ore', 'redstone_ore', 'gold_ore', 'diamond_ore', 'emerald_ore'] as const).map((ore) => {
                    const b = BLOCK_CONFIGS[ore]
                    return (
                      <li key={ore}>
                        <span>{t('games.minefall.oreRow', { name: t(`games.minefall.block.${ore}`), hp: b.hp })}</span>
                        <strong>+{(b.multiplierX100 / 100).toFixed(2)}×</strong>
                      </li>
                    )
                  })}
                </ul>
              </div>
              <div className="aero-card">
                <h4 className="section-title">{t('games.minefall.specialBlocksTitle')}</h4>
                <ul className="minefall-paytable-list">
                  <li><span>{t('games.minefall.specTnt')}</span><strong>{t('games.minefall.specTntDesc')}</strong></li>
                  <li><span>{t('games.minefall.specWorkbench')}</span><strong>{t('games.minefall.specWorkbenchDesc')}</strong></li>
                  <li><span>{t('games.minefall.specArrow')}</span><strong>{t('games.minefall.specArrowDesc')}</strong></li>
                  <li><span>{t('games.minefall.specSlime')}</span><strong>{t('games.minefall.specSlimeDesc')}</strong></li>
                </ul>
                <p className="muted" style={{ marginTop: 8 }}>
                  {t('games.minefall.publishedRtp', { rtp: formatReturn(mfRules.rtp_x10000) })}
                </p>
              </div>
            </div>
            {history.length > 0 ? (
              <div className="aero-card" style={{ marginTop: 12 }}>
                <h4 className="section-title">{t('games.minefall.recentSpins')}</h4>
                <ul className="minefall-paytable-list">
                  {history.slice(0, 6).map((h) => (
                    <li key={h.round_id}>
                      <span>
                        {h.mode === 'bonus_buy' ? t('games.minefall.modeBuy') : t('games.minefall.modeSpin')} · {h.reel_outcome === 'cross' ? t('games.minefall.missOutcome') : t(`games.minefall.pickaxe.${h.reel_outcome}`)}
                      </span>
                      <strong className={h.payout > 0 ? 'win-text' : 'loss-text'}>
                        {h.payout > 0 ? `+${formatCoins(h.payout, locale)} (${formatMultiplier(h.multiplier_x100)})` : formatCoinsLabel(0, locale)}
                      </strong>
                    </li>
                  ))}
                </ul>
              </div>
            ) : null}
          </div>
        </div>
      ) : null}
    </div>
  )
}
