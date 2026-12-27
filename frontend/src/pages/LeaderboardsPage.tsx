import { useEffect, useState, useMemo } from 'react'
import { formatDuration, getLeaderboards, type LeaderboardResponse } from '../lib/api'
import PlayerHead from '../components/PlayerHead'
import { formatNumber, plural, type Locale } from '../lib/i18n'
import { formatCoinsLabel } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { formatDistance } from '../lib/statsFormat'
import { useI18n } from '../lib/useI18n'
import SortHeader from '../components/SortHeader'
import WindowToolbar from '../components/WindowToolbar'
import SearchSuggest, { HighlightedText } from '../components/SearchSuggest'
import { rankFuzzyMatches } from '../lib/fuzzySearch'

const CATEGORY_IDS = ['balance', 'playtime', 'kills', 'mining', 'placed', 'distance', 'advancements'] as const

function formatLeaderboardScore(categoryId: string, value: number, locale: Locale): string {
  switch (categoryId) {
    case 'balance':
      return formatCoinsLabel(value, locale)
    case 'playtime':
      return formatDuration(value, locale)
    case 'kills':
      return `${formatNumber(locale, value)} ${plural(locale, value, {
        one: locale === 'en' ? 'kill' : 'убийство',
        few: 'убийства',
        many: 'убийств',
        other: locale === 'en' ? 'kills' : 'убийств',
      })}`
    case 'mining':
    case 'placed':
      return `${formatNumber(locale, value)} ${plural(locale, value, {
        one: locale === 'en' ? 'block' : 'блок',
        few: 'блока',
        many: 'блоков',
        other: locale === 'en' ? 'blocks' : 'блоков',
      })}`
    case 'distance':
      return formatDistance(value, locale)
    case 'advancements':
      return `${formatNumber(locale, value)} ${plural(locale, value, {
        one: locale === 'en' ? 'advancement' : 'достижение',
        few: 'достижения',
        many: 'достижений',
        other: locale === 'en' ? 'advancements' : 'достижений',
      })}`
    default:
      return formatNumber(locale, value)
  }
}

/** The overview cards name the unit in their badge, so narrow rows show the number alone. */
function formatOverviewScore(categoryId: string, value: number, locale: Locale): string {
  return categoryId === 'playtime' || categoryId === 'distance'
    ? formatLeaderboardScore(categoryId, value, locale)
    : formatNumber(locale, value)
}

type Props = {
  visible: boolean
  onOpenPlayer?: (uuid?: string) => void
  onOpenProfile?: (identifier: string) => void
  linkedUuids?: string[]
  currentUserId?: number | null
}

export default function LeaderboardsPage({ visible, onOpenPlayer, onOpenProfile, linkedUuids = [], currentUserId = null }: Props) {
  const { locale, t } = useI18n()
  const [activeCategory, setActiveCategory] = useState<string>('all')
  const [singleData, setSingleData] = useState<LeaderboardResponse | null>(null)
  const [allData, setAllData] = useState<Record<string, LeaderboardResponse>>({})
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [reloadKey, setReloadKey] = useState(0)
  const [search, setSearch] = useState('')
  const [sort, setSort] = useState<{ key: 'rank' | 'name' | 'score'; descending: boolean }>({ key: 'rank', descending: false })

  const categories = useMemo(
    () =>
      CATEGORY_IDS.map((id) => ({
        id,
        label: t(`lb.cat.${id}.label`),
        badge: t(`lb.cat.${id}.badge`),
        description: t(`lb.cat.${id}.desc`),
      })),
    [t],
  )

  useEffect(() => {
    if (!visible) return
    let active = true

    const load = async () => {
      try {
        if (activeCategory === 'all') {
          const results = await Promise.all(
            CATEGORY_IDS.map(async (id) => {
              const res = await getLeaderboards(id, 5)
              return [id, res] as const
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
          setError(t('lb.errLoad'))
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
  }, [visible, activeCategory, reloadKey, t])

  const selectCategory = (catId: string) => {
    if (catId === activeCategory) return
    setActiveCategory(catId)
    setSearch('')
    setSort({ key: 'rank', descending: false })
    setLoading(true)
  }

  const handleRetry = () => {
    setLoading(true)
    setError(null)
    setReloadKey((k) => k + 1)
  }

  const isUserEntry = (entry: { user_id?: number; uuid: string }) =>
    currentUserId != null && entry.user_id != null
      ? entry.user_id === currentUserId
      : Boolean(entry.uuid) && linkedUuids.includes(entry.uuid)

  const activeCategoryMeta = categories.find((c) => c.id === activeCategory)

  const filteredEntries = useMemo(() => {
    if (!singleData?.entries) return []
    const q = search.trim()
    if (q) {
      return rankFuzzyMatches(q, singleData.entries, (e) => displayPlayerName(e.username))
    }
    const direction = sort.descending ? -1 : 1
    return singleData.entries
      .slice()
      .sort((a, b) => direction * (
        sort.key === 'name'
          ? displayPlayerName(a.username).localeCompare(displayPlayerName(b.username))
          : sort.key === 'score' ? a.value - b.value || b.rank - a.rank : a.rank - b.rank
      ))
  }, [singleData, search, sort])

  const leaderboardSuggestions = useMemo(
    () =>
      (singleData?.entries ?? []).map((e) => ({
        id: e.uuid,
        label: displayPlayerName(e.username),
        meta: `#${e.rank}`,
      })),
    [singleData],
  )

  const sortBy = (key: 'rank' | 'name' | 'score') =>
    setSort((current) => ({ key, descending: current.key === key ? !current.descending : key === 'score' }))

  const renderRankBadge = (rank: number) => {
    if (rank === 1) return <span className="rank-badge rank-gold" title={t('lb.rankTitle', { rank: 1 })}>#1</span>
    if (rank === 2) return <span className="rank-badge rank-silver" title={t('lb.rankTitle', { rank: 2 })}>#2</span>
    if (rank === 3) return <span className="rank-badge rank-bronze" title={t('lb.rankTitle', { rank: 3 })}>#3</span>
    return <span className="rank-num">#{rank}</span>
  }

  const getAvatarRankClass = (rank: number) => {
    if (rank === 1) return 'rank-avatar-gold'
    if (rank === 2) return 'rank-avatar-silver'
    if (rank === 3) return 'rank-avatar-bronze'
    return ''
  }

  const playerCountLabel = `${formatNumber(locale, filteredEntries.length)} ${plural(locale, filteredEntries.length, {
    one: locale === 'en' ? 'player' : 'игрок',
    few: 'игрока',
    many: 'игроков',
    other: locale === 'en' ? 'players' : 'игроков',
  })}`

  return (
    <div className="workspace stats-workspace">
      <main className="main">
        <WindowToolbar
          title={t('lb.title')}
          status={activeCategory === 'all' ? t('lb.subtitleAll') : activeCategoryMeta?.description}
          tabs={
            <nav role="tablist" className="aero-tabs" aria-label={t('lb.categoriesAria')}>
              <button
                type="button"
                role="tab"
                aria-selected={activeCategory === 'all'}
                className="aero-tab"
                onClick={() => selectCategory('all')}
                data-ui-sound="click"
                aria-current={activeCategory === 'all' ? 'page' : undefined}
              >
                <span>{t('lb.allTables')}</span>
              </button>
              {categories.map((cat) => {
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
                  </button>
                )
              })}
            </nav>
          }
        />

        {loading && (activeCategory === 'all' ? Object.keys(allData).length === 0 : singleData === null) ? (
          <p className="loading">{t('lb.loading')}</p>
        ) : error ? (
          <div className="note" data-tone="error" role="alert">
            <p style={{ margin: '0 0 10px' }}>{error}</p>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={handleRetry}
            >
              {t('lb.retry')}
            </button>
          </div>
        ) : activeCategory === 'all' ? (
          /* Multi-table Grid (All Tables Overview) */
          <div className="leaderboard-tables-grid" aria-label={t('lb.allTablesAria')}>
            {categories.map((cat) => {
              const catData = allData[cat.id]
              const entries = catData?.entries ?? []
              return (
                <section key={cat.id} className="list-well" aria-label={t('lb.tableAria', { label: cat.label })}>
                  <div className="list-well-head" title={cat.description}>
                    <h2>{cat.label}</h2>
                    <span>{cat.badge}</span>
                  </div>

                  <div className="list-well-body">
                    <table className="aero-table">
                      <tbody>
                        {entries.length === 0 ? (
                          <tr>
                            <td colSpan={3} className="td-empty">
                              {t('lb.noRecords')}
                            </td>
                          </tr>
                        ) : (
                          entries.map((entry) => {
                            const isMe = isUserEntry(entry)
                            const openHandler = entry.uuid && onOpenProfile
                              ? () => onOpenProfile(entry.uuid)
                              : isMe && entry.uuid && onOpenPlayer
                                ? () => onOpenPlayer(entry.uuid)
                                : undefined
                            const canOpen = Boolean(openHandler)
                            return (
                              <tr
                                key={entry.user_id ?? entry.uuid}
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
                                    ? t('lb.viewProfileTitle', { name: displayPlayerName(entry.username) })
                                    : canOpen
                                      ? t('lb.viewControlsTitle', { name: displayPlayerName(entry.username) })
                                      : undefined
                                }
                              >
                                <td className="td-rank">{renderRankBadge(entry.rank)}</td>
                                <td>
                                  <div className="player-meta">
                                    <span className={`table-avatar ${getAvatarRankClass(entry.rank)}`}>
                                      <PlayerHead username={entry.username} textureHash={entry.skin_hash} />
                                    </span>
                                    <span className="player-name"><HighlightedText text={displayPlayerName(entry.username)} query={search} /></span>
                                    {isMe && <span className="aero-badge" data-tone="info">{t('lb.you')}</span>}
                                  </div>
                                </td>
                                <td className="td-score">
                                  <span className="score-val">{formatOverviewScore(cat.id, entry.value, locale)}</span>
                                </td>
                              </tr>
                            )
                          })
                        )}
                      </tbody>
                    </table>
                  </div>

                  <div className="list-well-foot">
                    <button
                      type="button"
                      className="btn-link"
                      onClick={() => selectCategory(cat.id)}
                      data-ui-sound="click"
                    >
                      {t('lb.viewTop50')}
                    </button>
                  </div>
                </section>
              )
            })}
          </div>
        ) : (
          /* Single Category Full Table (Top 50) */
          <section aria-label={t('lb.tableAria', { label: activeCategoryMeta?.label ?? '' })} style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div className="split-row">
              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => selectCategory('all')}
                  data-ui-sound="click"
                >
                  {t('lb.backAll')}
                </button>
                <span className="count">
                  {playerCountLabel}
                </span>
              </div>
              <div className="field lb-search">
                <SearchSuggest
                  query={search}
                  items={leaderboardSuggestions}
                  label={t('lb.searchAria', { label: activeCategoryMeta?.label ?? '' })}
                  onSelect={(item) => setSearch(item.label)}
                >
                  <input
                    type="search"
                    placeholder={t('lb.searchPlaceholder', { label: activeCategoryMeta?.label ?? '' })}
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    aria-label={t('lb.searchAria', { label: activeCategoryMeta?.label ?? '' })}
                  />
                </SearchSuggest>
                {search && (
                  <button
                    type="button"
                    className="btn btn-quiet btn-sm"
                    onClick={() => setSearch('')}
                    aria-label={t('lb.clearSearchAria')}
                  >
                    {t('lb.clearBtn')}
                  </button>
                )}
              </div>
            </div>

            {singleData?.entries.length === 0 ? (
              <div className="aero-card" style={{ textAlign: 'center', padding: 32 }}>
                <p style={{ margin: '0 0 4px', fontWeight: 600 }}>{t('lb.emptyCategory')}</p>
                <p className="muted" style={{ margin: 0, fontSize: 12 }}>
                  {t('lb.emptyCategoryHint')}
                </p>
              </div>
            ) : filteredEntries.length === 0 ? (
              <div className="aero-card" style={{ textAlign: 'center', padding: 32 }}>
                <p style={{ margin: '0 0 12px', fontWeight: 600 }}>
                  {t('lb.noMatches', { query: search, label: activeCategoryMeta?.label ?? '' })}
                </p>
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  onClick={() => setSearch('')}
                >
                  {t('lb.clearSearchBtn')}
                </button>
              </div>
            ) : (
              <div className="aero-table-wrap">
                <table className="aero-table">
                  <thead>
                    <tr>
                      <SortHeader className="th-rank" label={t('lb.colRank')} active={sort.key === 'rank'} descending={sort.descending} onSort={() => sortBy('rank')} />
                      <SortHeader label={t('lb.colPlayer')} active={sort.key === 'name'} descending={sort.descending} onSort={() => sortBy('name')} />
                      <SortHeader className="th-score" label={activeCategoryMeta?.label ?? ''} active={sort.key === 'score'} descending={sort.descending} onSort={() => sortBy('score')} />
                    </tr>
                  </thead>
                  <tbody>
                    {filteredEntries.map((entry) => {
                      const isMe = isUserEntry(entry)
                      const openHandler = entry.uuid && onOpenProfile
                        ? () => onOpenProfile(entry.uuid)
                        : isMe && entry.uuid && onOpenPlayer
                          ? () => onOpenPlayer(entry.uuid)
                          : undefined
                      const canOpen = Boolean(openHandler)
                      return (
                        <tr
                          key={entry.user_id ?? entry.uuid}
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
                              ? t('lb.viewProfileTitle', { name: displayPlayerName(entry.username) })
                              : canOpen
                                ? t('lb.viewControlsTitle', { name: displayPlayerName(entry.username) })
                                : undefined
                          }
                        >
                          <td className="td-rank">{renderRankBadge(entry.rank)}</td>
                          <td>
                            <div className="player-meta">
                              <span className={`table-avatar ${getAvatarRankClass(entry.rank)}`}>
                                <PlayerHead username={entry.username} textureHash={entry.skin_hash} />
                              </span>
                              <span className="player-name"><HighlightedText text={displayPlayerName(entry.username)} query={search} /></span>
                              {isMe && <span className="aero-badge" data-tone="info">{t('lb.you')}</span>}
                            </div>
                          </td>
                          <td className="td-score">
                            <span className="score-val">{formatLeaderboardScore(activeCategory, entry.value, locale)}</span>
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
