import { useCallback, useEffect, useState } from 'react'
import { getNewsPosts, type NewsCategory, type NewsPost } from '../lib/api'
import { formatDateTime } from '../lib/i18n'
import { useI18n } from '../lib/useI18n'
import RichNewsBody from '../components/RichNewsBody'
import WindowToolbar from '../components/WindowToolbar'
import { pollLive } from '../lib/live'

const CATEGORY_FILTERS: readonly ('all' | NewsCategory)[] = [
  'all',
  'announcement',
  'update',
  'event',
  'maintenance',
]

function categoryTone(category: NewsCategory): 'ok' | 'info' | 'warn' | 'accent' {
  switch (category) {
    case 'update':
      return 'ok'
    case 'event':
      return 'accent'
    case 'maintenance':
      return 'warn'
    default:
      return 'info'
  }
}

export default function NewsPage() {
  const { locale, t } = useI18n()
  const [category, setCategory] = useState<'all' | NewsCategory>('all')
  const [posts, setPosts] = useState<NewsPost[] | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')

  const load = useCallback(async (selected: 'all' | NewsCategory) => {
    setLoading(true)
    setError('')
    try {
      const data = await getNewsPosts(selected === 'all' ? undefined : selected)
      setPosts(data)
    } catch {
      setError(t('news.errLoad'))
    } finally {
      setLoading(false)
    }
  }, [t])

  useEffect(() => {
    let active = true
    const run = async () => {
      try {
        const data = await getNewsPosts(category === 'all' ? undefined : category)
        if (active) {
          setPosts(data)
          setError('')
        }
      } catch {
        if (active) setError(t('news.errLoad'))
      }
    }
    void run()
    const stop = pollLive(['news'], run, 60000)
    return () => {
      active = false
      stop()
    }
  }, [category, t])

  return (
    <div className="workspace stats-workspace">
      <main className="main">
        <WindowToolbar
          title={t('news.title')}
          status={t('news.subtitle')}
          tabs={
          <div className="segmented" role="tablist" aria-label={t('news.filterAria')}>
            {CATEGORY_FILTERS.map((item) => {
              const active = category === item
              return (
                <button
                  key={item}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  className={`stats-filter-pill${active ? ' is-active' : ''}`}
                  onClick={() => setCategory(item)}
                >
                  {t(`news.cat.${item}`)}
                </button>
              )
            })}
          </div>
          }
        >
          <button
            type="button"
            className="btn"
            disabled={loading}
            onClick={() => void load(category)}
          >
            {t('news.refresh')}
          </button>
        </WindowToolbar>

        {error && <p className="note" data-tone="error" role="alert">{error}</p>}
        {posts === null && !error && <p className="loading">{t('news.loading')}</p>}
        {posts !== null && posts.length === 0 && !error && (
          <p className="muted">{t('news.empty')}</p>
        )}

        {posts !== null && posts.length > 0 && (
          <div className="news-feed">
            {posts.map((post) => (
              <article key={post.id} className="aero-card news-card" data-pinned={post.pinned ? 'true' : undefined}>
                <header className="news-card-head">
                  <div className="news-card-badges">
                    {post.pinned && (
                      <span className="aero-badge" data-tone="accent">
                        {t('news.pinned')}
                      </span>
                    )}
                    <span className="aero-badge" data-tone={categoryTone(post.category)}>
                      {t(`news.cat.${post.category}`)}
                    </span>
                  </div>
                  <h2 className="news-card-title">{post.title}</h2>
                  <div className="news-card-meta">
                    <span>{t('news.byAuthor', { author: post.author_name })}</span>
                    <span>{' · '}</span>
                    <time dateTime={post.created_at}>{formatDateTime(locale, post.created_at)}</time>
                    {post.updated_at !== post.created_at && (
                      <>
                        <span>{' · '}</span>
                        <span>{t('news.edited')}</span>
                      </>
                    )}
                  </div>
                </header>

                {post.image_url && (
                  <div className="news-cover-wrap">
                    <img
                      src={post.image_url}
                      alt={post.title}
                      className="news-cover"
                      loading="lazy"
                    />
                  </div>
                )}

                <RichNewsBody content={post.body} />
              </article>
            ))}
          </div>
        )}
      </main>
    </div>
  )
}
