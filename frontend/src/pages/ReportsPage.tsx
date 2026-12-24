import { useCallback, useEffect, useState } from 'react'
import warningIcon from '../assets/icons/vista-warning.png'
import { useAuth } from '../lib/auth-context'
import { getMyReports, replyToMyReport, submitReport, type Report } from '../lib/api'
import { formatDateTime, type Locale } from '../lib/i18n'
import { useI18n } from '../lib/useI18n'
import {
  REPORT_KINDS,
  MAX_REPORT_BODY,
  MAX_REPORT_SUBJECT,
  reportKindLabel,
  reportSourceLabel,
  reportStatusLabel,
  sanitizeReportBody,
  sanitizeReportSubject,
  validateReportDraft,
  type ReportKind,
} from '../lib/reports'

type Props = {
  /** Opens the Account window (used by the sign-in call to action). */
  onOpenAccount?: () => void
  initialPlayerTarget?: { username: string; activation: number } | null
}

/**
 * The website half of the reporting system: the same reports that
 * `/report` creates in game. Every field is validated locally with the
 * pure helpers first — the server decides whatever it decides anyway.
 */
export default function ReportsPage({ onOpenAccount, initialPlayerTarget = null }: Props) {
  const { user } = useAuth()
  const { locale, t } = useI18n()
  const [kind, setKind] = useState<ReportKind>(initialPlayerTarget ? 'player' : 'bug')
  const [subject, setSubject] = useState('')
  const [target, setTarget] = useState(initialPlayerTarget?.username ?? '')
  const [seenTargetActivation, setSeenTargetActivation] = useState(initialPlayerTarget?.activation ?? 0)
  if (initialPlayerTarget && initialPlayerTarget.activation !== seenTargetActivation) {
    setSeenTargetActivation(initialPlayerTarget.activation)
    setKind('player')
    setTarget(initialPlayerTarget.username)
  }
  const [body, setBody] = useState('')
  const [submitting, setSubmitting] = useState(false)
  const [successNote, setSuccessNote] = useState('')
  const [formError, setFormError] = useState('')
  const [reports, setReports] = useState<Report[] | null>(null)
  const [listError, setListError] = useState('')
  const [listAttempt, setListAttempt] = useState(0)
  const [replyDrafts, setReplyDrafts] = useState<Record<string, string>>({})
  const [replyingId, setReplyingId] = useState<string | null>(null)
  const [replyNotice, setReplyNotice] = useState('')

  useEffect(() => {
    if (!user) return
    let active = true
    const load = async () => {
      try {
        const stored = await getMyReports()
        if (active) {
          setReports(stored)
          setListError('')
        }
      } catch (error) {
        if (active) setListError(describeSubmitError(error, locale, t))
      }
    }
    void load()
    const timer = window.setInterval(load, 30000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [user, listAttempt, locale, t])

  const validation = validateReportDraft({ kind, subject, body, targetUsername: target }, undefined, locale)

  const submit = useCallback(
    async (event: React.FormEvent) => {
      event.preventDefault()
      if (!user) return
      setFormError('')
      setSuccessNote('')
      const failure = validateReportDraft({ kind, subject, body, targetUsername: target }, undefined, locale)
      if (failure) {
        setFormError(failure)
        return
      }
      setSubmitting(true)
      try {
        await submitReport({
          kind,
          subject: sanitizeReportSubject(subject),
          body: sanitizeReportBody(body),
          ...(kind === 'player' ? { target_username: target.trim() } : {}),
        })
        setSuccessNote(t('reports.success'))
        setSubject('')
        setBody('')
        setTarget('')
        setListAttempt((value) => value + 1)
      } catch (error) {
        setFormError(describeSubmitError(error, locale, t))
      } finally {
        setSubmitting(false)
      }
    },
    [kind, subject, body, target, user, locale, t],
  )

  const sendReply = useCallback(
    async (reportId: string) => {
      const text = (replyDrafts[reportId] ?? '').trim()
      if (!text) return
      setReplyingId(reportId)
      setReplyNotice('')
      setListError('')
      try {
        await replyToMyReport(reportId, text)
        setReplyDrafts((prev) => ({ ...prev, [reportId]: '' }))
        setReplyNotice(t('reports.replySent'))
        setListAttempt((value) => value + 1)
      } catch (error) {
        const status = (error as { status?: number })?.status ?? 0
        if (status === 409) {
          setListError(t('reports.replyClosed'))
        } else {
          setListError(t('reports.errReply'))
        }
      } finally {
        setReplyingId(null)
      }
    },
    [replyDrafts, t],
  )

  if (!user) {
    return (
      <div className="workspace stats-workspace">
        <main className="main">
          <div className="page-head">
            <h1>{t('reports.title')}</h1>
            <p className="page-sub">{t('reports.guestSub')}</p>
          </div>
          <div className="note">
            <p>{t('reports.guestNote')}</p>
            {onOpenAccount && (
              <button type="button" className="btn btn-primary" onClick={onOpenAccount}>
                {t('reports.signIn')}
              </button>
            )}
          </div>
        </main>
      </div>
    )
  }

  return (
    <div className="workspace stats-workspace">
      <main className="main">
        <section className="reports-hero">
          <img src={warningIcon} alt="" className="reports-hero-icon" draggable={false} />
          <div>
            <h1>{t('reports.title')}</h1>
            <p className="page-sub">{t('reports.userSub')}</p>
          </div>
        </section>

        {successNote && <p className="note" data-tone="success" role="status">{successNote}</p>}
        {formError && <p className="note" data-tone="error" role="alert">{formError}</p>}

        <div className="reports-grid">
          <form className="reports-card" onSubmit={submit}>
            <div className="reports-card-head">
              <h2>{t('reports.newTitle')}</h2>
            </div>
            <div className="field">
              <span className="reports-field-label">{t('reports.kindLabel')}</span>
              <div className="reports-kind-pills" role="radiogroup" aria-label={t('reports.kindLabel')}>
                {REPORT_KINDS.map((value) => (
                  <button
                    key={value}
                    type="button"
                    role="radio"
                    aria-checked={kind === value}
                    className={`stats-filter-pill${kind === value ? ' is-active' : ''}`}
                    onClick={() => setKind(value)}
                  >
                    {reportKindLabel(value, locale)}
                  </button>
                ))}
              </div>
            </div>
            {kind === 'player' && (
              <div className="field" style={{ maxWidth: 320 }}>
                <label htmlFor="report-target">{t('reports.targetLabel')}</label>
                <input
                  id="report-target"
                  maxLength={20}
                  placeholder={t('reports.targetPlaceholder')}
                  value={target}
                  onChange={(event) => setTarget(event.target.value)}
                />
                <span className="field-hint">{t('reports.targetHint')}</span>
              </div>
            )}
            <div className="field">
              <label htmlFor="report-subject">{t('reports.subjectLabel')}</label>
              <input
                id="report-subject"
                maxLength={MAX_REPORT_SUBJECT}
                placeholder={t('reports.subjectPlaceholder')}
                value={subject}
                onChange={(event) => setSubject(event.target.value)}
                aria-invalid={formError !== '' && validation !== null}
              />
              <span className="field-hint">{t('reports.charsLeft', { count: MAX_REPORT_SUBJECT - subject.length })}</span>
            </div>
            <div className="field">
              <label htmlFor="report-body">{t('reports.bodyLabel')}</label>
              <textarea
                id="report-body"
                rows={5}
                maxLength={MAX_REPORT_BODY}
                placeholder={t('reports.bodyPlaceholder')}
                value={body}
                onChange={(event) => setBody(event.target.value)}
              />
              <span className="field-hint">{t('reports.charsLeft', { count: MAX_REPORT_BODY - body.length })}</span>
            </div>
            <div className="reports-submit-row">
              <button type="submit" className="btn btn-primary" disabled={submitting}>
                {submitting ? t('reports.sendingBtn') : t('reports.sendBtn')}
              </button>
            </div>
          </form>

          <section className="reports-card" aria-labelledby="my-reports-heading">
            <div className="reports-card-head">
              <h2 id="my-reports-heading">{t('reports.listTitle')}</h2>
              <button type="button" className="btn btn-quiet btn-sm" onClick={() => setListAttempt((value) => value + 1)}>
                {t('reports.refresh')}
              </button>
            </div>
            {reports === null && !listError && <p className="loading">{t('reports.loadingList')}</p>}
            {reports !== null && reports.length === 0 && (
              <div className="reports-empty">
                <img src={warningIcon} alt="" draggable={false} />
                <p>{t('reports.emptyList')}</p>
              </div>
            )}
            {reports !== null && reports.length > 0 && (
              <ul className="aero-list">
              {reports.map((report) => (
                <li key={report.id} className="aero-item-row">
                  <div className="aero-item-main">
                    <div className="aero-item-title">
                      <strong>{report.subject}</strong>
                      <span
                        className="aero-badge"
                        data-tone={
                          report.status === 'resolved'
                            ? 'ok'
                            : report.status === 'dismissed'
                              ? 'danger'
                              : report.status === 'reviewed'
                                ? 'info'
                                : 'warn'
                        }
                      >
                        {reportStatusLabel(report.status, locale)}
                      </span>
                      {report.source && (
                        <span
                          className="aero-badge"
                          data-tone={
                            report.source === 'game'
                              ? 'ok'
                              : report.source === 'discord'
                                ? 'accent'
                                : 'info'
                          }
                        >
                          {reportSourceLabel(report.source, locale)}
                        </span>
                      )}
                    </div>
                    <div className="aero-item-meta">
                      {reportKindLabel(report.kind, locale)}
                      {report.target_username ? ` · ${t('reports.reportedPlayer', { target: report.target_username })}` : ''}
                      {` · ${formatDateTime(locale, report.created_at)}`}
                    </div>
                    <details style={{ marginTop: 8 }}>
                      <summary className="btn btn-quiet">{t('reports.whatYouWrote')}</summary>
                      <p className="aero-item-body" style={{ marginTop: 6 }}>{report.body}</p>
                    </details>
                    {report.status_note && (!report.comments || report.comments.length === 0) && (
                      <p className="aero-item-meta" style={{ marginTop: 6 }}>{t('reports.operatorsNote', { note: report.status_note })}</p>
                    )}
                    {report.comments && report.comments.length > 0 && (
                      <div style={{ marginTop: 8, paddingTop: 8, borderTop: '1px solid var(--line)', display: 'grid', gap: 6 }}>
                        <strong style={{ fontSize: 12 }}>{t('reports.repliesTitle')}</strong>
                        {report.comments.map((c) => (
                          <div key={c.id} style={{ fontSize: 12.5, padding: '6px 8px', borderRadius: 6, background: 'var(--surface-glass, rgba(255,255,255,0.45))' }}>
                            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap', marginBottom: 2 }}>
                              <span className="aero-badge" data-tone={c.author_role === 'staff' ? 'ok' : 'info'}>
                                {c.author_role === 'staff' ? t('reports.replyRoleStaff') : t('reports.replyRoleYou')}
                              </span>
                              <strong>{c.author_name}</strong>
                              <span className="aero-badge" data-tone={c.source === 'game' ? 'ok' : c.source === 'discord' ? 'accent' : 'info'}>
                                {reportSourceLabel(c.source, locale)}
                              </span>
                              <span className="muted" style={{ fontSize: 11 }}>{formatDateTime(locale, c.created_at)}</span>
                            </div>
                            <p style={{ margin: 0, whiteSpace: 'pre-wrap' }}>{c.body}</p>
                          </div>
                        ))}
                      </div>
                    )}
                    {(report.status === 'open' || report.status === 'reviewed') && (
                      <form
                        style={{ display: 'flex', gap: 8, marginTop: 8, flexWrap: 'wrap' }}
                        onSubmit={(e) => {
                          e.preventDefault()
                          void sendReply(report.id)
                        }}
                      >
                        <input
                          type="text"
                          maxLength={2000}
                          placeholder={t('reports.replyPlaceholder')}
                          value={replyDrafts[report.id] ?? ''}
                          onChange={(e) => setReplyDrafts((prev) => ({ ...prev, [report.id]: e.target.value }))}
                          style={{ flex: '1 1 200px' }}
                        />
                        <button
                          type="submit"
                          className="btn btn-secondary btn-sm"
                          disabled={replyingId === report.id || !(replyDrafts[report.id] ?? '').trim()}
                        >
                          {replyingId === report.id ? t('reports.replySending') : t('reports.replySend')}
                        </button>
                      </form>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
          {replyNotice && <p className="note" data-tone="success" role="status">{replyNotice}</p>}
          {listError && <p className="note" data-tone="error" role="alert">{listError}</p>}
        </section>
        </div>
      </main>
    </div>
  )
}

function describeSubmitError(error: unknown, _locale: Locale, t: (key: string) => string): string {
  const status = (error as { status?: number })?.status ?? 0
  if (status === 401) return t('reports.err401')
  if (status === 429) return t('reports.err429')
  if (status >= 500) return t('reports.err5xx')
  if (status === 0) return t('reports.errNetwork')
  return t('reports.errOther')
}
