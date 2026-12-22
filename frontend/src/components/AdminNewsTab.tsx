import { useCallback, useEffect, useRef, useState } from 'react'
import {
  createAdminNewsPost,
  deleteAdminNewsPost,
  getNewsPosts,
  updateAdminNewsPost,
  type NewsCategory,
  type NewsPost,
} from '../lib/api'
import { formatDateTime } from '../lib/i18n'
import { useI18n } from '../lib/useI18n'
import { playSound } from '../lib/sounds'
import RichNewsBody from './RichNewsBody'

const CATEGORIES: readonly NewsCategory[] = ['announcement', 'update', 'event', 'maintenance']

type Props = {
  visible: boolean
}

export default function AdminNewsTab({ visible }: Props) {
  const { locale, t } = useI18n()
  const textareaRef = useRef<HTMLTextAreaElement | null>(null)
  const [posts, setPosts] = useState<NewsPost[]>([])
  const [loading, setLoading] = useState(false)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [editingId, setEditingId] = useState<string | null>(null)
  const [title, setTitle] = useState('')
  const [category, setCategory] = useState<NewsCategory>('announcement')
  const [imageUrl, setImageUrl] = useState('')
  const [pinned, setPinned] = useState(false)
  const [body, setBody] = useState('')
  const [mode, setMode] = useState<'edit' | 'preview'>('edit')

  const loadPosts = useCallback(async () => {
    setLoading(true)
    try {
      const data = await getNewsPosts(undefined, 50)
      setPosts(data)
    } catch {
      setError(t('admin.news.errLoad'))
    } finally {
      setLoading(false)
    }
  }, [t])

  useEffect(() => {
    if (!visible) return
    let active = true
    const run = async () => {
      try {
        const data = await getNewsPosts(undefined, 50)
        if (active) {
          setPosts(data)
          setError('')
        }
      } catch {
        if (active) setError(t('admin.news.errLoad'))
      }
    }
    void run()
    return () => {
      active = false
    }
  }, [visible, t])

  const resetForm = () => {
    setEditingId(null)
    setTitle('')
    setCategory('announcement')
    setImageUrl('')
    setPinned(false)
    setBody('')
    setMode('edit')
  }

  const wrapSelection = (before: string, after: string, placeholder: string) => {
    const el = textareaRef.current
    if (!el) {
      setBody((prev) => `${prev}${before}${placeholder}${after}`)
      return
    }
    const start = el.selectionStart
    const end = el.selectionEnd
    const selected = body.slice(start, end) || placeholder
    const next = `${body.slice(0, start)}${before}${selected}${after}${body.slice(end)}`
    setBody(next)
    setMode('edit')
    requestAnimationFrame(() => {
      el.focus()
      el.setSelectionRange(start + before.length, start + before.length + selected.length)
    })
  }

  const prefixLines = (prefix: string, placeholder: string) => {
    const el = textareaRef.current
    if (!el) {
      setBody((prev) => `${prev}${prev.endsWith('\n') || prev.length === 0 ? '' : '\n'}${prefix}${placeholder}`)
      return
    }
    const start = el.selectionStart
    const end = el.selectionEnd
    const selected = body.slice(start, end) || placeholder
    const transformed = selected
      .split('\n')
      .map((line, i) => `${prefix === '1. ' ? `${i + 1}. ` : prefix}${line}`)
      .join('\n')
    const needsLead = start > 0 && body[start - 1] !== '\n' ? '\n' : ''
    const next = `${body.slice(0, start)}${needsLead}${transformed}${body.slice(end)}`
    setBody(next)
    setMode('edit')
    requestAnimationFrame(() => {
      el.focus()
      el.setSelectionRange(start + needsLead.length, start + needsLead.length + transformed.length)
    })
  }

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    setError('')
    setNotice('')
    const trimmedTitle = title.trim()
    const trimmedBody = body.trim()
    if (!trimmedTitle || !trimmedBody) {
      setError(t('admin.news.errRequired'))
      return
    }
    setSaving(true)
    try {
      const payload = {
        title: trimmedTitle,
        body: trimmedBody,
        category,
        image_url: imageUrl.trim() || undefined,
        pinned,
      }
      if (editingId) {
        await updateAdminNewsPost(editingId, payload)
        setNotice(t('admin.news.okUpdated'))
      } else {
        await createAdminNewsPost(payload)
        setNotice(t('admin.news.okCreated'))
      }
      playSound('done')
      resetForm()
      await loadPosts()
    } catch {
      setError(t('admin.news.errSave'))
    } finally {
      setSaving(false)
    }
  }

  const handleEdit = (post: NewsPost) => {
    setEditingId(post.id)
    setTitle(post.title)
    setCategory(post.category)
    setImageUrl(post.image_url ?? '')
    setPinned(post.pinned)
    setBody(post.body)
    setMode('edit')
    setError('')
    setNotice('')
  }

  const handleDelete = async (postId: string) => {
    setError('')
    setNotice('')
    try {
      await deleteAdminNewsPost(postId)
      if (editingId === postId) resetForm()
      setNotice(t('admin.news.okDeleted'))
      await loadPosts()
    } catch {
      setError(t('admin.news.errDelete'))
    }
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
      <div>
        <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>{t('admin.news.title')}</h3>
        <p style={{ margin: '2px 0 0', fontSize: 12, color: 'var(--muted)' }}>{t('admin.news.subtitle')}</p>
      </div>

      {notice && <p className="note" data-tone="success" role="status">{notice}</p>}
      {error && <p className="note" data-tone="error" role="alert">{error}</p>}

      <form className="aero-card" onSubmit={handleSubmit} style={{ display: 'grid', gap: 12 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <strong style={{ fontSize: 14 }}>
            {editingId ? t('admin.news.editingHeading') : t('admin.news.newHeading')}
          </strong>
          {editingId && (
            <button type="button" className="btn btn-quiet btn-sm" onClick={resetForm}>
              {t('admin.news.cancelEdit')}
            </button>
          )}
        </div>

        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 10 }}>
          <div className="field">
            <label htmlFor="news-title">{t('admin.news.fieldTitle')}</label>
            <input
              id="news-title"
              type="text"
              maxLength={180}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={t('admin.news.titlePlaceholder')}
            />
          </div>
          <div className="field">
            <label htmlFor="news-category">{t('admin.news.fieldCategory')}</label>
            <select
              id="news-category"
              value={category}
              onChange={(e) => setCategory(e.target.value as NewsCategory)}
            >
              {CATEGORIES.map((c) => (
                <option key={c} value={c}>{t(`news.cat.${c}`)}</option>
              ))}
            </select>
          </div>
        </div>

        <div style={{ display: 'grid', gridTemplateColumns: '1fr auto', gap: 10, alignItems: 'end' }}>
          <div className="field">
            <label htmlFor="news-image">{t('admin.news.fieldImage')}</label>
            <input
              id="news-image"
              type="url"
              maxLength={500}
              value={imageUrl}
              onChange={(e) => setImageUrl(e.target.value)}
              placeholder="https://..."
            />
          </div>
          <label className="news-pin-toggle">
            <input
              type="checkbox"
              checked={pinned}
              onChange={(e) => setPinned(e.target.checked)}
            />
            <span>{t('admin.news.fieldPinned')}</span>
          </label>
        </div>

        <div className="field">
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
            <label htmlFor="news-body">{t('admin.news.fieldBody')}</label>
            <div style={{ display: 'flex', gap: 4 }}>
              <button
                type="button"
                className={`btn btn-sm ${mode === 'edit' ? 'btn-primary' : 'btn-secondary'}`}
                onClick={() => setMode('edit')}
              >
                {t('admin.news.modeEdit')}
              </button>
              <button
                type="button"
                className={`btn btn-sm ${mode === 'preview' ? 'btn-primary' : 'btn-secondary'}`}
                onClick={() => setMode('preview')}
              >
                {t('admin.news.modePreview')}
              </button>
            </div>
          </div>

          <div className="news-toolbar" role="toolbar" aria-label={t('admin.news.toolbarAria')}>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtBold')} onClick={() => wrapSelection('**', '**', 'жирный')}><strong>B</strong></button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtItalic')} onClick={() => wrapSelection('*', '*', 'курсив')}><em>I</em></button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtUnderline')} onClick={() => wrapSelection('__', '__', 'подчёркнутый')}><u>U</u></button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtStrike')} onClick={() => wrapSelection('~~', '~~', 'зачёркнутый')}><s>S</s></button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtSpoiler')} onClick={() => wrapSelection('||', '||', 'спойлер')}>||</button>
            <span className="news-toolbar-sep" aria-hidden="true" />
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtH2')} onClick={() => prefixLines('## ', 'Заголовок')}>H2</button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtH3')} onClick={() => prefixLines('### ', 'Подзаголовок')}>H3</button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtQuote')} onClick={() => prefixLines('> ', 'Цитата')}>“”</button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtUl')} onClick={() => prefixLines('- ', 'Пункт')}>• List</button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtOl')} onClick={() => prefixLines('1. ', 'Пункт')}>1. List</button>
            <span className="news-toolbar-sep" aria-hidden="true" />
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtCode')} onClick={() => wrapSelection('`', '`', 'code')}>{'`c`'}</button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtCodeBlock')} onClick={() => wrapSelection('\n```\n', '\n```\n', 'код')}>{'```'}</button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtLink')} onClick={() => wrapSelection('[', '](https://oasisaero.ru)', 'ссылка')}>Link</button>
            <button type="button" className="btn btn-quiet btn-sm" title={t('admin.news.fmtHr')} onClick={() => wrapSelection('\n---\n', '', '')}>—</button>
          </div>

          {mode === 'edit' ? (
            <textarea
              ref={textareaRef}
              id="news-body"
              rows={9}
              maxLength={12000}
              value={body}
              onChange={(e) => setBody(e.target.value)}
              placeholder={t('admin.news.bodyPlaceholder')}
              style={{ fontFamily: 'Consolas, ui-monospace, monospace', fontSize: 13 }}
            />
          ) : (
            <div className="news-preview-box">
              {body.trim() ? <RichNewsBody content={body} /> : <p className="muted" style={{ margin: 0 }}>{t('admin.news.previewEmpty')}</p>}
            </div>
          )}
          <span className="field-hint">{t('admin.news.charsLeft', { count: 12000 - body.length })}</span>
        </div>

        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
          <span className="muted" style={{ fontSize: 12 }}>{t('admin.news.syndicationHint')}</span>
          <button type="submit" className="btn btn-primary" disabled={saving || !title.trim() || !body.trim()}>
            {saving ? t('admin.news.savingBtn') : editingId ? t('admin.news.saveBtn') : t('admin.news.publishBtn')}
          </button>
        </div>
      </form>

      <div style={{ display: 'grid', gap: 10 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <strong style={{ fontSize: 14 }}>{t('admin.news.publishedTitle')}</strong>
          <button type="button" className="btn btn-quiet btn-sm" disabled={loading} onClick={() => void loadPosts()}>
            {t('news.refresh')}
          </button>
        </div>

        {loading && posts.length === 0 && <p className="loading">{t('news.loading')}</p>}
        {!loading && posts.length === 0 && <p className="muted">{t('news.empty')}</p>}

        {posts.map((post) => (
          <article key={post.id} className="aero-card" style={{ display: 'grid', gap: 6 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 10, flexWrap: 'wrap' }}>
              <div style={{ display: 'grid', gap: 3 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                  {post.pinned && <span className="aero-badge" data-tone="accent">{t('news.pinned')}</span>}
                  <span className="aero-badge" data-tone="info">{t(`news.cat.${post.category}`)}</span>
                  <strong>{post.title}</strong>
                </div>
                <span className="muted" style={{ fontSize: 12 }}>
                  {post.author_name} · {formatDateTime(locale, post.created_at)}
                </span>
              </div>
              <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
                <span className="aero-badge" data-tone={post.discord_published ? 'ok' : 'warn'}>
                  {post.discord_published ? 'Discord ✓' : 'Discord …'}
                </span>
                <span className="aero-badge" data-tone={post.telegram_published ? 'ok' : 'warn'}>
                  {post.telegram_published ? 'TGK ✓' : 'TGK …'}
                </span>
                <button type="button" className="btn btn-secondary btn-sm" onClick={() => handleEdit(post)}>
                  {t('admin.news.editBtn')}
                </button>
                <button type="button" className="btn btn-quiet btn-sm" onClick={() => void handleDelete(post.id)}>
                  {t('admin.news.deleteBtn')}
                </button>
              </div>
            </div>
          </article>
        ))}
      </div>
    </div>
  )
}
