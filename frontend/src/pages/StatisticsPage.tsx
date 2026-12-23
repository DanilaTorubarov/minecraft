import { useEffect, useState } from 'react'
import { formatDate, formatDuration, getTroutProgress, type StatsView, type TroutProgress } from '../lib/api'
import PlayerHead from '../components/PlayerHead'
import { useAuth } from '../lib/auth-context'
import { formatNumber } from '../lib/i18n'
import { formatCoinsLabel } from '../lib/minigames'
import { displayPlayerName } from '../lib/playerName'
import { STAT_GROUPS, countersOf, type StatCounters } from '../lib/statsFormat'
import { TROUT_ACHIEVEMENTS } from '../lib/trout'
import { useI18n } from '../lib/useI18n'

type Props = {
  onGoToAccount: () => void
  scope: string
  onSelectAccount: (scope: string) => void
  stats: StatsView | null
  loadError: string
  onRetry: () => void
}

/** The grouped metric cards, shared by the combined total and one account. */
function MetricCards({ values, activeGroup }: { values: StatCounters; activeGroup?: string }) {
  const { locale, t } = useI18n()
  const groups = activeGroup && activeGroup !== 'all'
    ? STAT_GROUPS.filter((g) => g.id === activeGroup)
    : STAT_GROUPS
  return (
    <div className="stats-groups">
      {groups.map((group) => (
        <section className="stats-group-card" key={group.id}>
          <div className="stats-group-head">
            <h2>{t(`stats.group.${group.id}`)}</h2>
            <span className="acct-pill">{group.metrics.length}</span>
          </div>
          <div className="stats-tile-grid">
            {group.metrics.map((metric) => (
              <div className="stats-tile" key={metric.key}>
                <span className="stats-tile-value">{metric.format(values[metric.key], locale)}</span>
                <span className="stats-tile-label">{t(`stats.metric.${metric.key}`)}</span>
              </div>
            ))}
          </div>
        </section>
      ))}
    </div>
  )
}

function TroutStatsSection({ trout }: { trout: TroutProgress | null }) {
  const { locale, t } = useI18n()
  if (trout === null || !trout.achievements.includes('clicks_1')) return null
  return (
    <section className="section" aria-label={t('stats.trout.title')}>
      <div className="section-head">
        <h2>{t('stats.trout.title')}</h2>
      </div>
      <div className="stat-grid">
        <div className="stat-card">
          <span className="stat-value">{formatNumber(locale, trout.clicks)}</span>
          <span className="stat-label">{t('stats.trout.clicks')}</span>
        </div>
        <div className="stat-card">
          <span className="stat-value">{formatNumber(locale, trout.golden_hits)}</span>
          <span className="stat-label">{t('stats.trout.golden')}</span>
        </div>
        <div className="stat-card">
          <span className="stat-value">
            {trout.achievements.length} / {TROUT_ACHIEVEMENTS.length}
          </span>
          <span className="stat-label">{t('stats.trout.achievements')}</span>
        </div>
      </div>
    </section>
  )
}

function StatisticsPage({ onGoToAccount, scope, onSelectAccount, stats, loadError, onRetry }: Props) {
  const { user } = useAuth()
  const { locale, t } = useI18n()
  const currentUserId = user?.id ?? null
  const [seenUserId, setSeenUserId] = useState<number | null>(currentUserId)
  const [trout, setTrout] = useState<TroutProgress | null>(null)
  const [activeGroup, setActiveGroup] = useState<string>('all')

  if (currentUserId !== seenUserId) {
    setSeenUserId(currentUserId)
    setTrout(null)
  }

  useEffect(() => {
    if (!user) return
    let active = true
    void getTroutProgress()
      .then((data) => {
        if (active) setTrout(data)
      })
      .catch(() => {
        // Never break statistics if trout stats are unavailable.
      })
    return () => {
      active = false
    }
  }, [user, stats])
  const retry = (
    <div className="note" data-tone="error" role="alert">
      <p>{loadError}</p>
      <button
        type="button"
        className="btn"
        onClick={onRetry}
      >
        {t('stats.retry')}
      </button>
    </div>
  )

  if (stats === null) {
    return (
      <div className="page-head">
        <h1>{t('stats.title')}</h1>
        <p className="page-sub">{t('stats.subLoading')}</p>
        {loadError !== '' ? retry : <p className="loading">{t('stats.loading')}</p>}
      </div>
    )
  }

  const { accounts, summary } = stats

  if (accounts.length === 0) {
    return (
      <>
        <div className="page-head">
          <h1>{t('stats.title')}</h1>
          <p className="page-sub">{t('stats.subEmpty')}</p>
        </div>
        {loadError !== '' && retry}
        <div className="note">
          <p>{t('stats.noAccounts')}</p>
          <button type="button" className="btn" onClick={onGoToAccount}>
            {t('stats.linkAccountBtn')}
          </button>
        </div>
        <TroutStatsSection trout={trout} />
      </>
    )
  }

  // One account: its own numbers, nothing borrowed from the other accounts.
  if (scope !== 'all') {
    const account = accounts.find((value) => value.uuid === scope)
    if (account !== undefined) {
      const detail = account.stats
      return (
        <>
          <div className="page-head">
            <h1 className="player-heading"><PlayerHead username={account.username} textureHash={account.skin_hash} />{displayPlayerName(account.username)}</h1>
            <p className="page-sub">
              <span className="row-id" title={account.uuid}>{account.uuid}</span>
              {' · '}{t('stats.linkedAt', { date: formatDate(account.linked_at, locale) })}
              {detail !== null && (
                <>
                  {' · '}{t('stats.firstSeen', { date: formatDate(detail.first_seen_at, locale) })}
                  {' · '}{t('stats.lastActive', { date: formatDate(detail.last_seen_at, locale) })}
                </>
              )}
            </p>
          </div>
          {loadError !== '' && retry}
          <section className="section">
            <div className="section-head">
              <h2>{t('stats.coinBalance')}</h2>
              <span className="count">{formatCoinsLabel(account.coins, locale)}</span>
            </div>
            <p className="page-sub">{t('stats.coinsOneAccountHint')}</p>
          </section>
          {detail !== null ? (
            <MetricCards values={countersOf(detail)} />
          ) : (
            <div className="note">
              <p>{t('stats.noActivityOne')}</p>
            </div>
          )}
          <TroutStatsSection trout={trout} />
          <button type="button" className="btn" onClick={() => onSelectAccount('all')}>
            {t('stats.openGlobal')}
          </button>
        </>
      )
    }
    return <div className="note"><p>{t('stats.unlinkedAccount')}</p><button className="btn" onClick={onGoToAccount}>{t('stats.manageLinked')}</button></div>
  }

  const hasActivity = summary.accounts_with_stats > 0

  return (
    <div className="stats-shell">
      <section className="stats-hero" aria-label={t('stats.title')}>
        <div className="stats-hero-left">
          <h1>{t('stats.title')}</h1>
          <p className="stats-hero-sub">
            {t('stats.subSummary', { accounts: summary.accounts, active: summary.accounts_with_stats })}
          </p>
        </div>
        <div className="stats-hero-balance">
          <span className="stats-hero-kicker">{t('stats.coinBalance')}</span>
          <strong className="stats-hero-value">{formatCoinsLabel(summary.coins, locale)}</strong>
        </div>
        <div className="stats-hero-accounts" aria-label={t('stats.perAccount')}>
          {accounts.map((account) => (
            <button
              key={account.uuid}
              type="button"
              className="stats-acct-chip"
              onClick={() => onSelectAccount(account.uuid)}
              aria-label={t('stats.showPlayerAria', { name: displayPlayerName(account.username) })}
            >
              <PlayerHead username={account.username} textureHash={account.skin_hash} />
              <span className="stats-acct-chip-name">{displayPlayerName(account.username)}</span>
              <span className="stats-acct-chip-coins">{formatNumber(locale, account.coins)}</span>
            </button>
          ))}
        </div>
      </section>

      {loadError !== '' && retry}

      {hasActivity ? (
        <>
          <div className="stats-filter-bar" role="tablist" aria-label={t('stats.combinedTotals')}>
            <button
              type="button"
              role="tab"
              aria-selected={activeGroup === 'all'}
              className={`stats-filter-pill${activeGroup === 'all' ? ' is-active' : ''}`}
              onClick={() => setActiveGroup('all')}
            >
              {locale === 'en' ? 'All' : 'Все'}
            </button>
            {STAT_GROUPS.map((group) => (
              <button
                key={group.id}
                type="button"
                role="tab"
                aria-selected={activeGroup === group.id}
                className={`stats-filter-pill${activeGroup === group.id ? ' is-active' : ''}`}
                onClick={() => setActiveGroup(group.id)}
              >
                {t(`stats.group.${group.id}`)}
              </button>
            ))}
          </div>
          <MetricCards values={countersOf(summary)} activeGroup={activeGroup} />
        </>
      ) : (
        <div className="note">
          <p>{t('stats.noActivityAll')}</p>
        </div>
      )}

      <section className="section">
        <div className="section-head">
          <h2>{t('stats.perAccount')}</h2>
          <span className="count">{accounts.length}</span>
        </div>
        <div className="panel">
          <ul className="rows">
            {accounts.map((account) => (
              <li className="stat-row" key={account.uuid}>
                <div>
                  <button
                    type="button"
                    className="stat-open"
                    onClick={() => onSelectAccount(account.uuid)}
                    aria-label={t('stats.showPlayerAria', { name: displayPlayerName(account.username) })}
                  >
                    <PlayerHead username={account.username} textureHash={account.skin_hash} />{displayPlayerName(account.username)}
                  </button>
                  <span className="row-id" title={account.uuid}>
                    {account.uuid}
                  </span>
                </div>
                <div className="stat-cell">
                  <span className="stat-cell-value">{formatNumber(locale, account.coins)}</span>
                  <span className="stat-cell-label">{t('stats.colCoins')}</span>
                </div>
                {account.stats === null ? (
                  <span className="stat-none">{t('stats.noActivityShort')}</span>
                ) : (
                  <>
                    <div className="stat-cell">
                      <span className="stat-cell-value">
                        {formatDuration(account.stats.play_seconds, locale)}
                      </span>
                      <span className="stat-cell-label">{t('stats.colPlayTime')}</span>
                    </div>
                    <div className="stat-cell">
                      <span className="stat-cell-value">
                        {formatNumber(locale, account.stats.blocks_placed)}
                      </span>
                      <span className="stat-cell-label">{t('stats.colPlaced')}</span>
                    </div>
                    <div className="stat-cell">
                      <span className="stat-cell-value">
                        {formatNumber(locale, account.stats.blocks_broken)}
                      </span>
                      <span className="stat-cell-label">{t('stats.colBroken')}</span>
                    </div>
                  </>
                )}
                <span className="stat-meta">
                  {account.stats !== null
                    ? `${t('stats.firstSeen', { date: formatDate(account.stats.first_seen_at, locale) })} · ${t('stats.lastActive', { date: formatDate(account.stats.last_seen_at, locale) })}`
                    : t('stats.linkedAt', { date: formatDate(account.linked_at, locale) })}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <TroutStatsSection trout={trout} />
    </div>
  )
}

export default StatisticsPage
