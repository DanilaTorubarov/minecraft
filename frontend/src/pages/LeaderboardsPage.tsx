import { useEffect, useState, useMemo } from 'react'
import { getLeaderboards, type LeaderboardResponse } from '../lib/api'
import PlayerHead from '../components/PlayerHead'
import { displayPlayerName } from '../lib/playerName'
import perfCenterIcon from '../assets/icons/vista-perf-center.png'

type Category = {
  id: string
  label: string
  badge: string
  description: string
}

const CATEGORIES: Category[] = [
  { id: 'balance', label: 'Wealth', badge: 'Coins', description: 'Richest realm tycoons with the highest accumulated balances' },
  { id: 'playtime', label: 'Play Time', badge: 'Time', description: 'Most dedicated adventurers who spent the longest time in the realm' },
  { id: 'kills', label: 'Mob Slayers', badge: 'Kills', description: 'Fiercest warriors vanquishing the most hostile monsters' },
  { id: 'mining', label: 'Master Miners', badge: 'Blocks', description: 'Diligent excavators who extracted the most blocks' },
  { id: 'placed', label: 'Builders', badge: 'Placed', description: 'Architects and engineers who placed the most blocks' },
  { id: 'distance', label: 'Adventurers', badge: 'Travel', description: 'Explorers who traversed the longest distances across dimensions' },
  { id: 'advancements', label: 'Achievements', badge: 'Records', description: 'Pioneers who unlocked the most server advancements' },
]

type Props = {
  visible: boolean
  onOpenPlayer?: (uuid?: string) => void
  onOpenProfile?: (identifier: string) => void
  linkedUuids?: string[]
}

export default function LeaderboardsPage({ visible, onOpenPlayer, onOpenProfile, linkedUuids = [] }: Props) {
  const [activeCategory, setActiveCategory] = useState<string>('all')
  const [singleData, setSingleData] = useState<LeaderboardResponse | null>(null)
  const [allData, setAllData] = useState<Record<string, LeaderboardResponse>>({})
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [reloadKey, setReloadKey] = useState(0)
  const [search, setSearch] = useState('')

  useEffect(() => {
    if (!visible) return
    let active = true

    const load = async () => {
      try {
        if (activeCategory === 'all') {
          const results = await Promise.all(
            CATEGORIES.map(async (c) => {
              const res = await getLeaderboards(c.id, 5)
              return [c.id, res] as const
            })
          )
          if (active) {
            const map: Record<string, LeaderboardResponse> = {}
            for (const [id, res] of results) {
              map[id] = res
            }
            setAllData(map)
            setError(null)
            setLoading(false)
          }
        } else {
          const res = await getLeaderboards(activeCategory, 50)
          if (active) {
            setSingleData(res)
            setError(null)
            setLoading(false)
          }
        }
      } catch {
        if (active) {
          setError('Could not load leaderboard tables from the realm server. Please check your connection.')
          setLoading(false)
        }
      }
    }

    load()
    const timer = setInterval(load, 30000)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [visible, activeCategory, reloadKey])

  const selectCategory = (catId: string) => {
    if (catId === activeCategory) return
    setActiveCategory(catId)
    setSearch('')
    setLoading(true)
  }

  const handleRetry = () => {
    setLoading(true)
    setError(null)
    setReloadKey((k) => k + 1)
  }

  const isUserAccount = (uuid: string) => linkedUuids.includes(uuid)

  const activeCategoryMeta = CATEGORIES.find((c) => c.id === activeCategory)

  const filteredEntries = useMemo(() => {
    if (!singleData?.entries) return []
    const q = search.trim().toLowerCase()
    if (!q) return singleData.entries
    return singleData.entries.filter((e) => e.username.toLowerCase().includes(q))
  }, [singleData, search])

  const renderRankBadge = (rank: number) => {
    if (rank === 1) return <span className="rank-badge rank-gold" title="Rank 1">#1</span>
    if (rank === 2) return <span className="rank-badge rank-silver" title="Rank 2">#2</span>
    if (rank === 3) return <span className="rank-badge rank-bronze" title="Rank 3">#3</span>
    return <span className="rank-num">#{rank}</span>
  }

  const getAvatarRankClass = (rank: number) => {
    if (rank === 1) return 'rank-avatar-gold'
    if (rank === 2) return 'rank-avatar-silver'
    if (rank === 3) return 'rank-avatar-bronze'
    return ''
  }

  return (
    <div className="workspace stats-workspace">
      <main className="main">
        <header className="page-head" style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
          <img src={perfCenterIcon} alt="" style={{ width: 36, height: 36, objectFit: 'contain', flexShrink: 0 }} />
          <div>
            <h1>Leaderboard Tables</h1>
            <p className="page-sub">
              {activeCategory === 'all'
                ? 'Server-wide rankings across wealth, activity, combat, and milestones.'
                : activeCategoryMeta?.description}
            </p>
          </div>
        </header>

        {/* Category Navigation Tabs */}
        <nav role="tablist" className="aero-tabs" aria-label="Leaderboard categories">
          <button
            type="button"
            role="tab"
            aria-selected={activeCategory === 'all'}
            className="aero-tab"
            onClick={() => selectCategory('all')}
            data-ui-sound="click"
            aria-current={activeCategory === 'all' ? 'page' : undefined}
          >
            <span>All Tables</span>
            <span className="aero-badge">Overview</span>
          </button>
          {CATEGORIES.map((cat) => {
            const isActive = cat.id === activeCategory
            return (
              <button
                key={cat.id}
                type="button"
                role="tab"
                aria-selected={isActive}
                className="aero-tab"
                onClick={() => selectCategory(cat.id)}
                data-ui-sound="click"
                aria-current={isActive ? 'page' : undefined}
              >
                <span>{cat.label}</span>
                <span className="aero-badge">{cat.badge}</span>
              </button>
            )
          })}
        </nav>

        {loading && (activeCategory === 'all' ? Object.keys(allData).length === 0 : singleData === null) ? (
          <p className="loading">Loading leaderboard tables…</p>
        ) : error ? (
          <div className="note" data-tone="error" role="alert">
            <p style={{ margin: '0 0 10px' }}>{error}</p>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={handleRetry}
            >
              Retry loading
            </button>
          </div>
        ) : activeCategory === 'all' ? (
          /* Multi-table Grid (All Tables Overview) */
          <div className="leaderboard-tables-grid" aria-label="All leaderboard tables">
            {CATEGORIES.map((cat) => {
              const catData = allData[cat.id]
              const entries = catData?.entries ?? []
              return (
                <section key={cat.id} className="aero-card" aria-label={`${cat.label} leaderboard`}>
                  <div className="aero-card-head">
                    <h2>{cat.label}</h2>
                    <span className="aero-badge" data-tone="info">{cat.badge}</span>
                  </div>
                  <p className="muted" style={{ margin: '0 0 12px', fontSize: 12 }}>
                    {cat.description}
                  </p>

                  <div className="aero-table-wrap">
                    <table className="aero-table">
                      <thead>
                        <tr>
                          <th className="th-rank">Rank</th>
                          <th>Player</th>
                          <th className="th-score">{cat.label}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {entries.length === 0 ? (
                          <tr>
                            <td colSpan={3} className="td-empty">
                              No records yet
                            </td>
                          </tr>
                        ) : (
                          entries.map((entry) => {
                            const isMe = isUserAccount(entry.uuid)
                            const openHandler = onOpenProfile
                              ? () => onOpenProfile(entry.uuid)
                              : isMe && onOpenPlayer
                                ? () => onOpenPlayer(entry.uuid)
                                : undefined
                            const canOpen = Boolean(openHandler)
                            return (
                              <tr
                                key={entry.uuid}
                                className={`lb-row ${isMe ? 'lb-row-me' : ''} ${canOpen ? 'lb-row-clickable' : ''}`}
                                onClick={openHandler}
                                role={canOpen ? 'button' : undefined}
                                tabIndex={canOpen ? 0 : undefined}
                                onKeyDown={openHandler ? (e) => {
                                  if (e.key === 'Enter' || e.key === ' ') {
                                    e.preventDefault()
                                    openHandler()
                                  }
                                } : undefined}
                                title={
                                  onOpenProfile
                                    ? `View ${displayPlayerName(entry.username)}'s profile`
                                    : canOpen
                                      ? `View ${displayPlayerName(entry.username)} in Player Controls`
                                      : undefined
                                }
                              >
                                <td className="td-rank">{renderRankBadge(entry.rank)}</td>
                                <td>
                                  <div className="player-meta">
                                    <span className={`table-avatar ${getAvatarRankClass(entry.rank)}`}>
                                      <PlayerHead username={entry.username} textureHash={entry.skin_hash} />
                                    </span>
                                    <span className="player-name">{displayPlayerName(entry.username)}</span>
                                    {isMe && <span className="aero-badge" data-tone="info">You</span>}
                                  </div>
                                </td>
                                <td className="td-score">
                                  <span className="score-val">{entry.formatted}</span>
                                </td>
                              </tr>
                            )
                          })
                        )}
                      </tbody>
                    </table>
                  </div>

                  <div style={{ marginTop: 12, display: 'flex', justifyContent: 'flex-end' }}>
                    <button
                      type="button"
                      className="btn btn-secondary btn-sm"
                      onClick={() => selectCategory(cat.id)}
                      data-ui-sound="click"
                    >
                      View top 50 →
                    </button>
                  </div>
                </section>
              )
            })}
          </div>
        ) : (
          /* Single Category Full Table (Top 50) */
          <section aria-label={`${activeCategoryMeta?.label} leaderboard table`} style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div className="aero-card" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: 12 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => selectCategory('all')}
                  data-ui-sound="click"
                >
                  ← All Tables
                </button>
                <span className="aero-badge" data-tone="info">
                  {filteredEntries.length} {filteredEntries.length === 1 ? 'player' : 'players'}
                </span>
              </div>
              <div className="field" style={{ display: 'flex', alignItems: 'center', gap: 8, margin: 0 }}>
                <input
                  type="search"
                  placeholder={`Search in ${activeCategoryMeta?.label}…`}
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  aria-label={`Search players in ${activeCategoryMeta?.label} table`}
                  style={{ width: 210, minHeight: 33, padding: '6px 10px' }}
                />
                {search && (
                  <button
                    type="button"
                    className="btn btn-quiet btn-sm"
                    onClick={() => setSearch('')}
                    aria-label="Clear search"
                  >
                    Clear
                  </button>
                )}
              </div>
            </div>

            {singleData?.entries.length === 0 ? (
              <div className="aero-card" style={{ textAlign: 'center', padding: 32 }}>
                <p style={{ margin: '0 0 4px', fontWeight: 600 }}>No player records yet in this category.</p>
                <p className="muted" style={{ margin: 0, fontSize: 12 }}>
                  Play on the realm to climb the leaderboard tables!
                </p>
              </div>
            ) : filteredEntries.length === 0 ? (
              <div className="aero-card" style={{ textAlign: 'center', padding: 32 }}>
                <p style={{ margin: '0 0 12px', fontWeight: 600 }}>
                  No players matching &ldquo;{search}&rdquo; in {activeCategoryMeta?.label}.
                </p>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => setSearch('')}
                >
                  Clear search
                </button>
              </div>
            ) : (
              <div className="aero-table-wrap">
                <table className="aero-table">
                  <thead>
                    <tr>
                      <th className="th-rank">Rank</th>
                      <th>Player</th>
                      <th className="th-score">{activeCategoryMeta?.label}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {filteredEntries.map((entry) => {
                      const isMe = isUserAccount(entry.uuid)
                      const openHandler = onOpenProfile
                        ? () => onOpenProfile(entry.uuid)
                        : isMe && onOpenPlayer
                          ? () => onOpenPlayer(entry.uuid)
                          : undefined
                      const canOpen = Boolean(openHandler)
                      return (
                        <tr
                          key={entry.uuid}
                          className={`lb-row ${isMe ? 'lb-row-me' : ''} ${canOpen ? 'lb-row-clickable' : ''}`}
                          onClick={openHandler}
                          role={canOpen ? 'button' : undefined}
                          tabIndex={canOpen ? 0 : undefined}
                          onKeyDown={openHandler ? (e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                              e.preventDefault()
                              openHandler()
                            }
                          } : undefined}
                          title={
                            onOpenProfile
                              ? `View ${displayPlayerName(entry.username)}'s profile`
                              : canOpen
                                ? `View ${displayPlayerName(entry.username)} in Player Controls`
                                : undefined
                          }
                        >
                          <td className="td-rank">{renderRankBadge(entry.rank)}</td>
                          <td>
                            <div className="player-meta">
                              <span className={`table-avatar ${getAvatarRankClass(entry.rank)}`}>
                                <PlayerHead username={entry.username} textureHash={entry.skin_hash} />
                              </span>
                              <span className="player-name">{displayPlayerName(entry.username)}</span>
                              {isMe && <span className="aero-badge" data-tone="info">You</span>}
                            </div>
                          </td>
                          <td className="td-score">
                            <span className="score-val">{entry.formatted}</span>
                          </td>
                        </tr>
                      )
                    })}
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
