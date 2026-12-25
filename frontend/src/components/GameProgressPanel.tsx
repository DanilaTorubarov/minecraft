import { useEffect, useState } from 'react'
import { getGameProgress, type GameProgress } from '../lib/api'
import { advancementRows, generalStats, ITEM_COLUMNS, itemStats, mobStats, type ItemColumn } from '../lib/gameProgress'
import { formatDateTime, formatNumber } from '../lib/i18n'
import type { AdvancementTab } from '../lib/locales/minecraftProgress'
import { badgeProgressPercent } from '../lib/profileFeed'
import { useI18n } from '../lib/useI18n'
import SortHeader from './SortHeader'

const PAGE = 60
const ADVANCEMENT_TABS: AdvancementTab[] = ['story', 'nether', 'end', 'adventure', 'husbandry']

type StatView = 'general' | 'items' | 'mobs'
type Sort<K extends string> = { key: K; down: boolean }

function nextSort<K extends string>(current: Sort<K>, key: K): Sort<K> {
  return current.key === key ? { key, down: !current.down } : { key, down: key !== 'name' }
}

function Statistics({ progress }: { progress: GameProgress }) {
  const { locale, t } = useI18n()
  const [view, setView] = useState<StatView>('general')
  const [query, setQuery] = useState('')
  const [shown, setShown] = useState(PAGE)
  const [itemSort, setItemSort] = useState<Sort<ItemColumn | 'name'>>({ key: 'mined', down: true })
  const [mobSort, setMobSort] = useState<Sort<'name' | 'killed' | 'killedBy'>>({ key: 'killed', down: true })

  const needle = query.trim().toLocaleLowerCase(locale)
  const matches = (row: { name: string }) => row.name.toLocaleLowerCase(locale).includes(needle)
  const order = (a: number, b: number, names: number, down: boolean) => (down ? b - a : a - b) || names

  const general = view === 'general' ? generalStats(progress, locale).filter(matches) : []
  const items = view === 'items'
    ? itemStats(progress, locale).filter(matches).sort((a, b) => {
        const names = a.name.localeCompare(b.name, locale)
        const key = itemSort.key
        return key === 'name' ? (itemSort.down ? -names : names) : order(a.counts[key], b.counts[key], names, itemSort.down)
      })
    : []
  const mobs = view === 'mobs'
    ? mobStats(progress, locale).filter(matches).sort((a, b) => {
        const names = a.name.localeCompare(b.name, locale)
        const key = mobSort.key
        return key === 'name' ? (mobSort.down ? -names : names) : order(a[key], b[key], names, mobSort.down)
      })
    : []
  const total = view === 'general' ? general.length : view === 'items' ? items.length : mobs.length
  const count = (value: number) => (value === 0 ? <span className="muted">–</span> : formatNumber(locale, value))

  return (
    <section className="section" aria-label={t('progress.statsTitle')}>
      <div className="section-head"><h2>{t('progress.statsTitle')}</h2></div>
      <div className="progress-tools">
        <div className="segmented" role="tablist" aria-label={t('progress.statsTitle')}>
          {(['general', 'items', 'mobs'] as const).map((id) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={view === id}
              className={`stats-filter-pill${view === id ? ' is-active' : ''}`}
              onClick={() => { setView(id); setShown(PAGE) }}
            >
              {t(`progress.view.${id}`)}
            </button>
          ))}
        </div>
        <input
          type="search"
          className="toolbar-search"
          value={query}
          onChange={(e) => { setQuery(e.target.value); setShown(PAGE) }}
          placeholder={t('progress.search')}
          aria-label={t('progress.search')}
        />
      </div>

      {total === 0 ? (
        <p className="note">{t(needle ? 'progress.noMatch' : 'progress.nothingYet')}</p>
      ) : view === 'general' ? (
        <dl className="aero-card progress-general">
          {general.map((row) => (
            <div key={row.id}>
              <dt>{row.name}</dt>
              <dd>{row.value}</dd>
            </div>
          ))}
        </dl>
      ) : (
        <div className="aero-table-wrap progress-table-wrap">
          <table className="aero-table progress-table">
            <thead>
              {view === 'items' ? (
                <tr>
                  <SortHeader label={t('progress.col.item')} active={itemSort.key === 'name'} descending={itemSort.down} onSort={() => setItemSort(nextSort(itemSort, 'name'))} />
                  {ITEM_COLUMNS.map((column) => (
                    <SortHeader key={column} className="th-score" label={t(`progress.col.${column}`)} active={itemSort.key === column} descending={itemSort.down} onSort={() => setItemSort(nextSort(itemSort, column))} />
                  ))}
                </tr>
              ) : (
                <tr>
                  <SortHeader label={t('progress.col.mob')} active={mobSort.key === 'name'} descending={mobSort.down} onSort={() => setMobSort(nextSort(mobSort, 'name'))} />
                  <SortHeader className="th-score" label={t('progress.col.killed')} active={mobSort.key === 'killed'} descending={mobSort.down} onSort={() => setMobSort(nextSort(mobSort, 'killed'))} />
                  <SortHeader className="th-score" label={t('progress.col.killedBy')} active={mobSort.key === 'killedBy'} descending={mobSort.down} onSort={() => setMobSort(nextSort(mobSort, 'killedBy'))} />
                </tr>
              )}
            </thead>
            <tbody>
              {items.slice(0, shown).map((row) => (
                <tr key={row.id}>
                  <td>{row.name}</td>
                  {ITEM_COLUMNS.map((column) => <td key={column} className="td-score">{count(row.counts[column])}</td>)}
                </tr>
              ))}
              {mobs.slice(0, shown).map((row) => (
                <tr key={row.id}>
                  <td>{row.name}</td>
                  <td className="td-score">{count(row.killed)}</td>
                  <td className="td-score">{count(row.killedBy)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {view !== 'general' && total > shown && (
        <button type="button" className="btn" onClick={() => setShown((n) => n + PAGE)}>
          {t('progress.more', { count: formatNumber(locale, total - shown) })}
        </button>
      )}
    </section>
  )
}

function Advancements({ progress }: { progress: GameProgress }) {
  const { locale, t } = useI18n()
  const [tab, setTab] = useState<AdvancementTab>('story')
  const rows = advancementRows(progress)
  const done = rows.filter((row) => row.done).length

  return (
    <section className="section" aria-label={t('progress.advTitle')}>
      <div className="section-head">
        <h2>{t('progress.advTitle')}</h2>
        <span className="aero-badge">{t('profile.badgesUnlocked', { unlocked: done, total: rows.length })}</span>
      </div>
      <div className="segmented" role="tablist" aria-label={t('progress.advTitle')}>
        {ADVANCEMENT_TABS.map((id) => {
          const own = rows.filter((row) => row.info.tab === id)
          return (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={tab === id}
              className={`stats-filter-pill${tab === id ? ' is-active' : ''}`}
              onClick={() => setTab(id)}
            >
              {t(`progress.adv.${id}`)} {own.filter((row) => row.done).length}/{own.length}
            </button>
          )
        })}
      </div>
      <ul className="adv-grid">
        {rows.filter((row) => row.info.tab === tab).map(({ info, done: isDone, steps, at }) => {
          const secret = info.hidden && !isDone
          const pct = badgeProgressPercent(steps, info.steps)
          return (
            <li key={info.id} className="aero-card adv-card" data-unlocked={isDone ? 'true' : 'false'}>
              <span className="adv-medal" data-frame={info.frame} aria-hidden="true" />
              <div className="adv-body">
                <strong>{secret ? t('progress.secret') : info.title[locale]}</strong>
                <p className="muted">{secret ? t('progress.secretHint') : info.desc[locale]}</p>
                {isDone ? (
                  <span className="adv-meta">{at ? t('progress.doneAt', { date: formatDateTime(locale, at) }) : t('profile.badgeUnlocked')}</span>
                ) : info.steps > 1 && !secret ? (
                  <div className="profile-progress-row">
                    <div className="profile-progress-track"><div className="profile-progress-fill" style={{ width: `${pct}%` }} /></div>
                    <span className="adv-meta">{steps} / {info.steps}</span>
                  </div>
                ) : null}
                {info.frame !== 'task' && <span className="adv-meta">{t(`progress.frame.${info.frame}`)}</span>}
              </div>
            </li>
          )
        })}
      </ul>
    </section>
  )
}

/** The game's statistics or advancements of one player, loaded when first shown. */
export default function GameProgressPanel({ uuid, view }: { uuid: string; view: 'stats' | 'advancements' }) {
  const { locale, t } = useI18n()
  const [progress, setProgress] = useState<GameProgress | null>(null)
  const [failed, setFailed] = useState(false)
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    let active = true
    getGameProgress(uuid)
      .then((data) => { if (active) { setProgress(data); setFailed(false) } })
      .catch(() => { if (active) setFailed(true) })
    return () => { active = false }
  }, [uuid, attempt])

  if (failed) {
    return (
      <div className="note" data-tone="error" role="alert">
        <p>{t('progress.error')}</p>
        <button type="button" className="btn" onClick={() => setAttempt((n) => n + 1)}>{t('profile.refresh')}</button>
      </div>
    )
  }
  if (progress === null) return <p className="loading">{t('progress.loading')}</p>
  if (progress.updated_at === null) return <p className="note">{t('progress.notReported')}</p>
  return (
    <>
      {view === 'stats' ? <Statistics progress={progress} /> : <Advancements progress={progress} />}
      <p className="muted progress-updated">{t('progress.updated', { date: formatDateTime(locale, progress.updated_at) })}</p>
    </>
  )
}
