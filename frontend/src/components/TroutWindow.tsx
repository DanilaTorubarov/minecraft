import { useCallback, useEffect, useRef, useState } from 'react'
import {
  getTroutLeaderboard,
  getTroutProgress,
  recordTroutClicks,
  type TroutLeaderboardEntry,
} from '../lib/api'
import { useAuth } from '../lib/auth-context'
import { formatNumber } from '../lib/i18n'
import { displayPlayerName } from '../lib/playerName'
import { playSound } from '../lib/sounds'
import {
  TROUT_ACHIEVEMENTS,
  evaluateTroutAchievements,
  isFastCombo,
  nextClickMilestone,
  type TroutAchievementIconKey,
} from '../lib/trout'
import { playTroutSound } from '../lib/troutAudio'
import { useI18n } from '../lib/useI18n'
import coinIcon from '../assets/icons/coin.webp'
import bookIcon from '../assets/icons/vista-book-3.webp'
import collabIcon from '../assets/icons/vista-collab.webp'
import firewallOnIcon from '../assets/icons/vista-firewall-on.webp'
import getStartedIcon from '../assets/icons/vista-get-started.webp'
import netcenterIcon from '../assets/icons/vista-netcenter.webp'
import perfCenterIcon from '../assets/icons/vista-perf-center.webp'
import personalizationIcon from '../assets/icons/vista-personalization.webp'
import globeIcon from '../assets/icons/vista-search-globe.webp'
import gamepadIcon from '../assets/icons/minigames-gamepad.webp'

const TROUT_ICON_SRC: Record<TroutAchievementIconKey, string> = {
  splash: getStartedIcon,
  ripple: globeIcon,
  bubble: personalizationIcon,
  wave: netcenterIcon,
  trident: collabIcon,
  diamond: perfCenterIcon,
  crown: firewallOnIcon,
  abyss: bookIcon,
  combo: gamepadIcon,
  golden: coinIcon,
}

type Props = {
  visible: boolean
}

type Bubble = {
  id: number
  x: number
  y: number
  size: number
  golden: boolean
}

export default function TroutWindow({ visible }: Props) {
  const { user } = useAuth()
  const { locale, t } = useI18n()

  const currentUserId = user?.id ?? null
  const [seenUserId, setSeenUserId] = useState<number | null>(currentUserId)
  const [activeTab, setActiveTab] = useState<'aquarium' | 'leaderboard'>('aquarium')
  const [leaderboard, setLeaderboard] = useState<TroutLeaderboardEntry[]>([])
  const [lbLoaded, setLbLoaded] = useState(false)
  const [lbLoading, setLbLoading] = useState(false)
  const [lbError, setLbError] = useState(false)
  const [clicks, setClicks] = useState(0)
  const [goldenHits, setGoldenHits] = useState(0)
  const [achievements, setAchievements] = useState<string[]>([])
  const [toastQueue, setToastQueue] = useState<string[]>([])
  const [goldenBanner, setGoldenBanner] = useState(false)
  const [syncError, setSyncError] = useState(false)
  const [squish, setSquish] = useState<{ scaleX: number; scaleY: number; rotate: number }>({
    scaleX: 1,
    scaleY: 1,
    rotate: 0,
  })
  const [bubbles, setBubbles] = useState<Bubble[]>([])

  const pendingDeltaRef = useRef(0)
  const pendingGoldenRef = useRef(0)
  const pendingComboRef = useRef(false)
  const recentTimestampsRef = useRef<number[]>([])
  const flushTimerRef = useRef<number | null>(null)
  const squishTimerRef = useRef<number | null>(null)
  const goldenTimerRef = useRef<number | null>(null)
  const nextBubbleIdRef = useRef(1)
  const userIdRef = useRef<number | null>(currentUserId)
  const flushClicksRef = useRef<() => Promise<void>>(async () => {})

  if (currentUserId !== seenUserId) {
    setSeenUserId(currentUserId)
    setClicks(0)
    setGoldenHits(0)
    setAchievements([])
    setSyncError(false)
  }

  useEffect(() => {
    userIdRef.current = currentUserId
    if (currentUserId === null) {
      pendingDeltaRef.current = 0
      pendingGoldenRef.current = 0
      pendingComboRef.current = false
    }
  }, [currentUserId])

  const enqueueToasts = useCallback((ids: readonly string[]) => {
    if (ids.length === 0) return
    playSound('done')
    setToastQueue((prev) => [...prev, ...ids.filter((id) => !prev.includes(id))])
  }, [])

  useEffect(() => {
    if (toastQueue.length === 0) return
    const timer = window.setTimeout(() => {
      setToastQueue((prev) => prev.slice(1))
    }, 3400)
    return () => window.clearTimeout(timer)
  }, [toastQueue])

  const flushClicks = useCallback(async () => {
    if (flushTimerRef.current !== null) {
      window.clearTimeout(flushTimerRef.current)
      flushTimerRef.current = null
    }
    const delta = pendingDeltaRef.current
    const golden = pendingGoldenRef.current
    const fastCombo = pendingComboRef.current
    if (delta <= 0 || userIdRef.current === null) return

    // Cap single request delta to backend max (500), keep remainder for immediate follow-up
    const sendDelta = Math.min(500, delta)
    const sendGolden = Math.min(50, sendDelta, golden)
    pendingDeltaRef.current -= sendDelta
    pendingGoldenRef.current -= sendGolden
    pendingComboRef.current = false

    try {
      const updated = await recordTroutClicks({
        delta: sendDelta,
        golden: sendGolden,
        fast_combo: fastCombo,
      })
      setSyncError(false)
      setClicks((prev) => Math.max(prev, updated.clicks + pendingDeltaRef.current))
      setGoldenHits((prev) => Math.max(prev, updated.golden_hits + pendingGoldenRef.current))
      setAchievements((prev) => {
        const merged = new Set([...prev, ...updated.achievements])
        return [...merged]
      })
      enqueueToasts(updated.newly_unlocked)
      if (pendingDeltaRef.current > 0) {
        flushTimerRef.current = window.setTimeout(() => {
          void flushClicksRef.current()
        }, 120)
      }
    } catch {
      pendingDeltaRef.current += sendDelta
      pendingGoldenRef.current += sendGolden
      if (fastCombo) pendingComboRef.current = true
      setSyncError(true)
    }
  }, [enqueueToasts])

  useEffect(() => {
    flushClicksRef.current = flushClicks
  }, [flushClicks])

  // Load persisted progress on sign-in or window open
  useEffect(() => {
    if (!user) return
    let active = true
    void getTroutProgress()
      .then((data) => {
        if (!active) return
        setSyncError(false)
        setClicks((prev) => Math.max(prev, data.clicks + pendingDeltaRef.current))
        setGoldenHits((prev) => Math.max(prev, data.golden_hits + pendingGoldenRef.current))
        setAchievements((prev) => [...new Set([...prev, ...data.achievements])])
      })
      .catch(() => {
        if (active) setSyncError(true)
      })
    return () => {
      active = false
    }
  }, [user, visible])

  // Flush queued clicks when window closes or unmounts
  useEffect(() => {
    if (!visible && pendingDeltaRef.current > 0) {
      void flushClicks()
    }
  }, [visible, flushClicks])

  useEffect(() => {
    return () => {
      if (flushTimerRef.current !== null) window.clearTimeout(flushTimerRef.current)
      if (squishTimerRef.current !== null) window.clearTimeout(squishTimerRef.current)
      if (goldenTimerRef.current !== null) window.clearTimeout(goldenTimerRef.current)
      if (pendingDeltaRef.current > 0 && userIdRef.current !== null) {
        void flushClicks()
      }
    }
  }, [flushClicks])

  const handleTroutClick = (event: React.MouseEvent<HTMLButtonElement>) => {
    const now = Date.now()
    const golden = Math.random() < 0.01
    playTroutSound(golden)

    // Springy squish + tilt feedback
    const tilt = (Math.random() - 0.5) * 14
    setSquish({ scaleX: 1.13, scaleY: 0.87, rotate: tilt })
    if (squishTimerRef.current !== null) window.clearTimeout(squishTimerRef.current)
    squishTimerRef.current = window.setTimeout(() => {
      setSquish({ scaleX: 0.96, scaleY: 1.05, rotate: -tilt * 0.3 })
      squishTimerRef.current = window.setTimeout(() => {
        setSquish({ scaleX: 1, scaleY: 1, rotate: 0 })
      }, 95)
    }, 85)

    // Spawn 2 translucent bubbles at click coordinates (or center on keyboard activation)
    const rect = event.currentTarget.getBoundingClientRect()
    const relX = event.clientX > 0 ? event.clientX - rect.left : rect.width / 2
    const relY = event.clientY > 0 ? event.clientY - rect.top : rect.height / 2
    const spawned: Bubble[] = Array.from({ length: golden ? 5 : 2 }, () => ({
      id: nextBubbleIdRef.current++,
      x: relX + (Math.random() - 0.5) * 44,
      y: relY + (Math.random() - 0.5) * 24,
      size: 10 + Math.random() * 14,
      golden,
    }))
    setBubbles((prev) => [...prev.slice(-18), ...spawned])
    window.setTimeout(() => {
      const ids = new Set(spawned.map((b) => b.id))
      setBubbles((prev) => prev.filter((b) => !ids.has(b.id)))
    }, 850)

    if (golden) {
      setGoldenBanner(true)
      if (goldenTimerRef.current !== null) window.clearTimeout(goldenTimerRef.current)
      goldenTimerRef.current = window.setTimeout(() => setGoldenBanner(false), 2400)
    }

    // Track fast combo (15 taps inside 3 seconds)
    const recent = recentTimestampsRef.current.filter((ts) => now - ts <= 3000)
    recent.push(now)
    recentTimestampsRef.current = recent
    const hitCombo = isFastCombo(recent, now, 3000, 15)

    const nextClicks = clicks + 1
    const nextGolden = goldenHits + (golden ? 1 : 0)
    setClicks(nextClicks)
    if (golden) setGoldenHits(nextGolden)

    // Optimistic local achievement evaluation (authoritative evaluation also runs on server)
    const evaluated = evaluateTroutAchievements(nextClicks, nextGolden, hitCombo, achievements)
    if (evaluated.newlyUnlocked.length > 0) {
      setAchievements(evaluated.achievements)
      enqueueToasts(evaluated.newlyUnlocked)
    }

    if (user) {
      pendingDeltaRef.current += 1
      if (golden) pendingGoldenRef.current += 1
      if (hitCombo) pendingComboRef.current = true
      if (flushTimerRef.current === null) {
        flushTimerRef.current = window.setTimeout(() => {
          void flushClicks()
        }, 450)
      }
    }
  }

  const nextGoal = nextClickMilestone(clicks)
  const prevGoal = nextGoal && nextGoal > 1 ? nextGoal / 10 : 0
  const progressPct =
    nextGoal === null
      ? 100
      : Math.min(100, Math.max(0, ((clicks - prevGoal) / (nextGoal - prevGoal)) * 100))

  const activeToast = toastQueue[0]

  const refreshLeaderboard = useCallback(async () => {
    setLbLoading(true)
    setLbError(false)
    try {
      if (pendingDeltaRef.current > 0 && userIdRef.current !== null) {
        await flushClicks()
      }
      const rows = await getTroutLeaderboard()
      setLeaderboard(rows)
      setLbLoaded(true)
    } catch {
      setLbError(true)
    } finally {
      setLbLoading(false)
    }
  }, [flushClicks])

  useEffect(() => {
    if (!visible || activeTab !== 'leaderboard') return
    let active = true
    void (async () => {
      try {
        if (pendingDeltaRef.current > 0 && userIdRef.current !== null) {
          await flushClicks()
        }
        const rows = await getTroutLeaderboard()
        if (!active) return
        setLeaderboard(rows)
        setLbLoaded(true)
        setLbError(false)
      } catch {
        if (active) setLbError(true)
      }
    })()
    return () => {
      active = false
    }
  }, [visible, activeTab, flushClicks])

  return (
    <div className="workspace stats-workspace">
      <main className="main trout-main">
        <div className="page-head">
          <h1>{t('trout.windowTitle')}</h1>
          <p className="page-sub">{t('trout.subtitle')}</p>
        </div>

        <nav className="aero-tabs" role="tablist" aria-label={t('trout.windowTitle')} style={{ marginBottom: 14 }}>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'aquarium'}
            className="aero-tab"
            onClick={() => {
              playSound('click')
              setActiveTab('aquarium')
            }}
          >
            <img src={globeIcon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
            <span>{t('trout.tab.aquarium')}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'leaderboard'}
            className="aero-tab"
            onClick={() => {
              playSound('click')
              setActiveTab('leaderboard')
            }}
          >
            <img src={perfCenterIcon} alt="" style={{ width: 15, height: 15, objectFit: 'contain' }} />
            <span>{t('trout.tab.leaderboard')}</span>
          </button>
        </nav>

        {activeTab === 'aquarium' ? (
          <>
            <section className="section">
              <div className="trout-tank">
                <div className="trout-tank-gloss" aria-hidden="true" />
                <div className="trout-overlay-slot" aria-live="polite">
                  {activeToast && (
                    <div className="note trout-toast" data-tone="success" role="status">
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                        <img
                          src={TROUT_ICON_SRC[TROUT_ACHIEVEMENTS.find((item) => item.id === activeToast)?.icon ?? 'splash']}
                          alt=""
                          style={{ width: 16, height: 16, objectFit: 'contain' }}
                        />
                        {t('trout.unlockedToast', { title: t(`trout.ach.${activeToast}.title`) })}
                      </span>
                    </div>
                  )}
                  {goldenBanner && (
                    <div className="note trout-golden-banner" data-tone="warn" role="status">
                      {t('trout.goldenBanner')}
                    </div>
                  )}
                </div>

                <div className="trout-stats-row">
                  <div className="stat-card trout-stat-card">
                    <span className="stat-value">{formatNumber(locale, clicks)}</span>
                    <span className="stat-label">{t('trout.clicksLabel')}</span>
                  </div>
                  <div className="stat-card trout-stat-card" data-golden={goldenHits > 0 ? 'true' : undefined}>
                    <span className="stat-value">{formatNumber(locale, goldenHits)}</span>
                    <span className="stat-label">{t('trout.goldenLabel')}</span>
                  </div>
                </div>

            <button
              type="button"
              className="trout-fish-btn"
              data-ui-sound="none"
              data-golden={goldenBanner ? 'true' : undefined}
              onClick={handleTroutClick}
              aria-label={t('trout.clickAria')}
              style={{
                transform: `scale(${squish.scaleX}, ${squish.scaleY}) rotate(${squish.rotate}deg)`,
              }}
            >
              <svg viewBox="0 0 260 150" className="trout-svg" aria-hidden="true">
                <defs>
                  <linearGradient id="troutBodyGrad" x1="0%" y1="0%" x2="100%" y2="100%">
                    <stop offset="0%" stopColor={goldenBanner ? '#fef08a' : '#7dd3fc'} />
                    <stop offset="48%" stopColor={goldenBanner ? '#f59e0b' : '#10b981'} />
                    <stop offset="100%" stopColor={goldenBanner ? '#b45309' : '#0284c7'} />
                  </linearGradient>
                  <linearGradient id="troutBellyGrad" x1="0%" y1="0%" x2="0%" y2="100%">
                    <stop offset="0%" stopColor="rgba(255,255,255,0.65)" />
                    <stop offset="100%" stopColor={goldenBanner ? '#fde68a' : '#e0f2fe'} />
                  </linearGradient>
                  <linearGradient id="troutFinGrad" x1="0%" y1="0%" x2="100%" y2="100%">
                    <stop offset="0%" stopColor={goldenBanner ? '#fde047' : '#38bdf8'} stopOpacity="0.88" />
                    <stop offset="100%" stopColor={goldenBanner ? '#d97706' : '#0369a1'} stopOpacity="0.92" />
                  </linearGradient>
                  <linearGradient id="troutGloss" x1="0%" y1="0%" x2="0%" y2="100%">
                    <stop offset="0%" stopColor="rgba(255,255,255,0.85)" />
                    <stop offset="100%" stopColor="rgba(255,255,255,0)" />
                  </linearGradient>
                </defs>

                {/* Tail fin */}
                <path
                  d="M 188 74 L 244 36 C 234 62, 234 86, 244 114 Z"
                  fill="url(#troutFinGrad)"
                  stroke="rgba(255,255,255,0.7)"
                  strokeWidth="2"
                  strokeLinejoin="round"
                />
                {/* Dorsal fin */}
                <path
                  d="M 104 34 Q 134 8, 162 36 Z"
                  fill="url(#troutFinGrad)"
                  stroke="rgba(255,255,255,0.65)"
                  strokeWidth="1.8"
                  strokeLinejoin="round"
                />
                {/* Pelvic & anal fins */}
                <path
                  d="M 118 112 Q 134 134, 152 110 Z"
                  fill="url(#troutFinGrad)"
                  stroke="rgba(255,255,255,0.55)"
                  strokeWidth="1.5"
                />
                {/* Main glossy body */}
                <path
                  d="M 22 76 C 36 32, 112 22, 196 64 C 204 68, 204 82, 196 86 C 112 128, 36 118, 22 76 Z"
                  fill="url(#troutBodyGrad)"
                  stroke="rgba(255,255,255,0.85)"
                  strokeWidth="2.5"
                />
                {/* Iridescent belly */}
                <path
                  d="M 28 79 C 56 108, 128 112, 188 84 C 138 96, 68 94, 28 79 Z"
                  fill="url(#troutBellyGrad)"
                  opacity="0.88"
                />
                {/* Pink-aqua trout stripe */}
                <path
                  d="M 62 72 Q 124 66, 182 74 Q 124 81, 62 77 Z"
                  fill={goldenBanner ? 'rgba(254, 240, 138, 0.7)' : 'rgba(244, 114, 182, 0.45)'}
                />
                {/* Trout spots */}
                <circle cx="96" cy="54" r="3" fill="rgba(12, 74, 110, 0.45)" />
                <circle cx="114" cy="49" r="2.4" fill="rgba(12, 74, 110, 0.45)" />
                <circle cx="132" cy="57" r="3.2" fill="rgba(12, 74, 110, 0.4)" />
                <circle cx="150" cy="53" r="2.5" fill="rgba(12, 74, 110, 0.4)" />
                <circle cx="166" cy="61" r="2.2" fill="rgba(12, 74, 110, 0.35)" />
                {/* Aqua specular highlight */}
                <path
                  d="M 38 64 C 66 36, 134 32, 178 58 C 134 45, 72 47, 38 64 Z"
                  fill="url(#troutGloss)"
                />
                {/* Pectoral fin */}
                <path
                  d="M 78 82 Q 108 86, 102 104 Q 82 99, 78 82 Z"
                  fill="url(#troutFinGrad)"
                  stroke="rgba(255,255,255,0.75)"
                  strokeWidth="1.5"
                />
                {/* Gill curve */}
                <path
                  d="M 66 56 Q 76 74, 66 94"
                  fill="none"
                  stroke="rgba(255,255,255,0.65)"
                  strokeWidth="2.2"
                  strokeLinecap="round"
                />
                {/* Eye */}
                <circle cx="46" cy="65" r="8" fill="#ffffff" stroke="rgba(14,116,144,0.5)" strokeWidth="1.5" />
                <circle cx="44" cy="65" r="4.5" fill="#0f172a" />
                <circle cx="42.5" cy="63" r="1.8" fill="#ffffff" />
                {/* Smile */}
                <path
                  d="M 24 77 Q 32 82, 39 78"
                  fill="none"
                  stroke="rgba(255,255,255,0.85)"
                  strokeWidth="2"
                  strokeLinecap="round"
                />
              </svg>

              {bubbles.map((bubble) => (
                <span
                  key={bubble.id}
                  className="trout-bubble"
                  data-golden={bubble.golden ? 'true' : undefined}
                  style={{
                    left: bubble.x,
                    top: bubble.y,
                    width: bubble.size,
                    height: bubble.size,
                  }}
                  aria-hidden="true"
                />
              ))}
            </button>

            <div className="trout-progress-wrap">
              <div className="trout-progress-meta">
                <span>
                  {nextGoal !== null
                    ? t('trout.nextMilestone', { target: formatNumber(locale, nextGoal) })
                    : t('trout.allMilestonesDone')}
                </span>
                <span>{Math.round(progressPct)}%</span>
              </div>
              <div className="trout-progress-track">
                <div className="trout-progress-fill" style={{ width: `${progressPct}%` }} />
              </div>
            </div>
          </div>
        </section>

        {!user && (
          <p className="note" data-tone="info" style={{ marginTop: 12 }}>
            {t('trout.guestNote')}
          </p>
        )}

        {user && syncError && (
          <p className="note" data-tone="error" style={{ marginTop: 12 }}>
            {t('trout.syncError')}
          </p>
        )}

        <section className="section" style={{ marginTop: 18 }}>
          <div className="section-head">
            <h2>
              {t('trout.achievementsTitle', {
                done: achievements.length,
                total: TROUT_ACHIEVEMENTS.length,
              })}
            </h2>
          </div>
          <div className="trout-achievements-grid">
            {TROUT_ACHIEVEMENTS.map((item) => {
              const unlocked = achievements.includes(item.id)
              return (
                <div
                  key={item.id}
                  className="trout-ach-card"
                  data-unlocked={unlocked ? 'true' : 'false'}
                >
                  <img
                    src={TROUT_ICON_SRC[item.icon]}
                    alt=""
                    className="trout-ach-icon"
                    style={{ width: 20, height: 20, objectFit: 'contain' }}
                  />
                  <div className="trout-ach-copy">
                    <div className="trout-ach-title">{t(`trout.ach.${item.id}.title`)}</div>
                    <div className="trout-ach-desc">{t(`trout.ach.${item.id}.desc`)}</div>
                  </div>
                  <span className="aero-badge" data-tone={unlocked ? 'ok' : undefined}>
                    {unlocked ? t('trout.unlockedBadge') : t('trout.lockedBadge')}
                  </span>
                </div>
              )
            })}
              </div>
            </section>
          </>
        ) : (
          <section className="section">
            <div className="section-head">
              <h2>{t('trout.lb.title')}</h2>
              <button
                type="button"
                className="btn btn-secondary btn-sm section-action"
                disabled={lbLoading}
                onClick={() => {
                  playSound('click')
                  void refreshLeaderboard()
                }}
              >
                {t('trout.lb.refresh')}
              </button>
            </div>

            {lbError ? (
              <p className="note" data-tone="error" role="alert">
                {t('trout.lb.errLoad')}
              </p>
            ) : !lbLoaded ? (
              <p className="loading">{t('trout.lb.loading')}</p>
            ) : leaderboard.length === 0 ? (
              <div className="note">
                <p>{t('trout.lb.empty')}</p>
              </div>
            ) : (
              <div className="panel" style={{ overflowX: 'auto' }}>
                <table className="trout-lb-table">
                  <thead>
                    <tr>
                      <th>{t('trout.lb.colRank')}</th>
                      <th>{t('trout.lb.colPlayer')}</th>
                      <th style={{ textAlign: 'right' }}>{t('trout.lb.colClicks')}</th>
                      <th style={{ textAlign: 'right' }}>{t('trout.lb.colGolden')}</th>
                      <th style={{ textAlign: 'right' }}>{t('trout.lb.colAch')}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {leaderboard.map((entry) => (
                      <tr key={`${entry.rank}-${entry.display_name}`} data-self={entry.is_self ? 'true' : undefined}>
                        <td className="trout-lb-rank">#{entry.rank}</td>
                        <td>
                          <span style={{ fontWeight: entry.is_self ? 700 : 600 }}>
                            {displayPlayerName(entry.display_name)}
                          </span>
                          {entry.is_self && (
                            <span className="aero-badge" data-tone="info" style={{ marginLeft: 6, fontSize: 11 }}>
                              {t('trout.lb.youBadge')}
                            </span>
                          )}
                        </td>
                        <td style={{ textAlign: 'right', fontWeight: 700, fontVariantNumeric: 'tabular-nums' }}>
                          {formatNumber(locale, entry.clicks)}
                        </td>
                        <td style={{ textAlign: 'right', fontVariantNumeric: 'tabular-nums' }}>
                          {formatNumber(locale, entry.golden_hits)}
                        </td>
                        <td style={{ textAlign: 'right', fontVariantNumeric: 'tabular-nums' }}>
                          {entry.achievements_count} / {TROUT_ACHIEVEMENTS.length}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        )}
      </main>
    </div>
  )
}
