import { useCallback, useEffect, useState } from 'react'
import { useAuth } from '../lib/auth-context'
import { getMyReports, submitReport, type Report } from '../lib/api'
import {
  REPORT_KINDS,
  REPORT_KIND_LABEL,
  MAX_REPORT_BODY,
  MAX_REPORT_SUBJECT,
  reportKindLabel,
  reportStatusLabel,
  validateReportDraft,
  type ReportKind,
} from '../lib/reports'

type Props = {
  /** Opens the Account window (used by the sign-in call to action). */
  onOpenAccount?: () => void
  initialPlayerTarget?: { username: string; activation: number } | null
}

const SUCCESS_NOTE = 'Report sent. The operators will look at it here or in game.'

/**
 * The website half of the reporting system: the same reports that
 * `/report` creates in game. Every field is validated locally with the
 * pure helpers first — the server decides whatever it decides anyway.
 */
export default function ReportsPage({ onOpenAccount, initialPlayerTarget = null }: Props) {
  const { user } = useAuth()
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
        if (active) setListError(describeSubmitError(error))
      }
    }
    void load()
    const timer = window.setInterval(load, 30000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [user, listAttempt])

  const validation = validateReportDraft({ kind, subject, body, targetUsername: target })

  const submit = useCallback(
    async (event: React.FormEvent) => {
      event.preventDefault()
      if (!user) return
      setFormError('')
      setSuccessNote('')
      const failure = validateReportDraft({ kind, subject, body, targetUsername: target })
      if (failure) {
        setFormError(failure)
        return
      }
      setSubmitting(true)
      try {
        await submitReport({
          kind,
          subject,
          body,
          ...(kind === 'player' ? { target_username: target.trim() } : {}),
        })
        setSuccessNote(SUCCESS_NOTE)
        setSubject('')
        setBody('')
        setTarget('')
        setListAttempt((value) => value + 1)
      } catch (error) {
        setFormError(describeSubmitError(error))
      } finally {
        setSubmitting(false)
      }
    },
    [kind, subject, body, target, user],
  )

  if (!user) {
    return (
      <div className="workspace stats-workspace">
        <main className="main">
          <div className="page-head">
            <h1>Reports</h1>
            <p className="page-sub">Tell the operators about a bug, a player, or anything else.</p>
          </div>
          <div className="note">
            <p>Log in to send a report. Your name is attached so operators can follow up, and the same reports arrive through <code>/report</code> in game.</p>
            {onOpenAccount && (
              <button type="button" className="btn btn-primary" onClick={onOpenAccount}>
                Sign in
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
        <div className="page-head">
          <h1>Reports</h1>
          <p className="page-sub">
            Report a bug, a player, or anything else. In game you can use <code>/report</code>; both land in the same queue.
          </p>
        </div>

        {successNote && <p className="note" data-tone="success" role="status">{successNote}</p>}
        {formError && <p className="note" data-tone="error" role="alert">{formError}</p>}

        <form className="section" onSubmit={submit}>
          <div className="section-head"><h2>New report</h2></div>
          <div className="field" style={{ maxWidth: 420 }}>
            <label htmlFor="report-kind">What is it about?</label>
            <select id="report-kind" value={kind} onChange={(event) => setKind(event.target.value as ReportKind)}>
              {REPORT_KINDS.map((value) => (
                <option key={value} value={value}>{REPORT_KIND_LABEL[value]}</option>
              ))}
            </select>
          </div>
          {kind === 'player' && (
            <div className="field" style={{ maxWidth: 320, marginTop: 10 }}>
              <label htmlFor="report-target">Player name</label>
              <input
                id="report-target"
                maxLength={20}
                placeholder=".Name or Steve — exactly as you see it"
                value={target}
                onChange={(event) => setTarget(event.target.value)}
              />
              <span className="field-hint">Exactly as you see it, including a Bedrock dot.</span>
            </div>
          )}
          <div className="field" style={{ marginTop: 10 }}>
            <label htmlFor="report-subject">Short title</label>
            <input
              id="report-subject"
              maxLength={MAX_REPORT_SUBJECT}
              placeholder="e.g. Chest contents vanish on restart"
              value={subject}
              onChange={(event) => setSubject(event.target.value)}
              aria-invalid={formError !== '' && validation !== null}
            />
            <span className="field-hint">{MAX_REPORT_SUBJECT - subject.length} characters left</span>
          </div>
          <div className="field" style={{ marginTop: 10 }}>
            <label htmlFor="report-body">What happened?</label>
            <textarea
              id="report-body"
              rows={5}
              maxLength={MAX_REPORT_BODY}
              placeholder="What you did, what you expected, and what happened instead."
              value={body}
              onChange={(event) => setBody(event.target.value)}
            />
            <span className="field-hint">{MAX_REPORT_BODY - body.length} characters left</span>
          </div>
          <p style={{ marginTop: 12 }}>
            <button type="submit" className="btn btn-primary" disabled={submitting}>
              {submitting ? 'Sending…' : 'Send report'}
            </button>
          </p>
        </form>

        <section className="section" aria-labelledby="my-reports-heading">
          <div className="section-head">
            <h2 id="my-reports-heading">Your reports</h2>
            <button type="button" className="btn btn-quiet" onClick={() => setListAttempt((value) => value + 1)}>
              Refresh
            </button>
          </div>
          {reports === null && !listError && <p className="loading">Loading your reports…</p>}
          {reports !== null && reports.length === 0 && (
            <p className="muted">Nothing reported yet. If something breaks, this is the fastest way to be heard.</p>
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
                        {reportStatusLabel(report.status)}
                      </span>
                    </div>
                    <div className="aero-item-meta">
                      {reportKindLabel(report.kind)}
                      {report.target_username ? ` · reported player: ${report.target_username}` : ''}
                      {` · ${new Date(report.created_at).toLocaleString()}`}
                    </div>
                    <details style={{ marginTop: 8 }}>
                      <summary className="btn btn-quiet">What you wrote</summary>
                      <p className="aero-item-body" style={{ marginTop: 6 }}>{report.body}</p>
                    </details>
                    {report.status_note && (
                      <p className="aero-item-meta" style={{ marginTop: 6 }}>Operators: {report.status_note}</p>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
          {listError && <p className="note" data-tone="error" role="alert">{listError}</p>}
        </section>
      </main>
    </div>
  )
}

function describeSubmitError(error: unknown): string {
  const status = (error as { status?: number })?.status ?? 0
  if (status === 401) return 'Your session ended. Log in again and try once more.'
  if (status === 429) return 'You already sent a report in the last minute — wait a bit and send again.'
  if (status >= 500) return 'The server could not store that report. Try again in a moment.'
  if (status === 0) return 'Could not reach the server. Check your connection and try again.'
  return 'The report was not accepted. Check the fields and try again.'
}
