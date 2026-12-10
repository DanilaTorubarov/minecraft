// Pure, asset-free helpers for the players & bug reports system.
// No DOM/Vite assets — `node --test` loads this module directly.

import { translate, type Locale } from './i18n.ts'

export type ReportKind = 'bug' | 'player' | 'other'
export type ReportStatus = 'open' | 'reviewed' | 'resolved' | 'dismissed'

export const REPORT_KINDS: readonly ReportKind[] = ['bug', 'player', 'other']
export const REPORT_STATUSES: readonly ReportStatus[] = ['open', 'reviewed', 'resolved', 'dismissed']

export const MAX_REPORT_SUBJECT = 120
export const MAX_REPORT_BODY = 4000

export const REPORT_KIND_LABEL: Record<ReportKind, string> = {
  bug: 'Bug in the server',
  player: 'Report a player',
  other: 'Something else',
}

export const REPORT_STATUS_LABEL: Record<ReportStatus, string> = {
  open: 'Open',
  reviewed: 'Reviewed',
  resolved: 'Resolved',
  dismissed: 'Dismissed',
}

export type ReportDraft = {
  kind: string
  subject: string
  body: string
  targetUsername?: string
}

export type ReportTargetRule = {
  minName: number
  maxName: number
}

const DEFAULT_TARGET_RULE: ReportTargetRule = { minName: 3, maxName: 20 }

function isMinecraftName(value: string, rule: ReportTargetRule): boolean {
  return (
    value.length >= rule.minName &&
    value.length <= rule.maxName &&
    [...value].every((ch) => /[A-Za-z0-9_.]/.test(ch))
  )
}

/**
 * Mirror of the server-side validation. Returns an error message, or null when
 * the draft may be sent. Never fabricates target data — the name is exactly
 * what the reporter typed.
 */
export function validateReportDraft(
  draft: ReportDraft,
  rule: ReportTargetRule = DEFAULT_TARGET_RULE,
  locale: Locale = 'en',
): string | null {
  const kind = draft.kind.trim().toLowerCase()
  if (kind !== 'bug' && kind !== 'player' && kind !== 'other') {
    return translate(locale, 'reports.val.pickKind')
  }
  const subject = draft.subject.trim()
  const body = draft.body.trim()
  if (subject.length === 0) return translate(locale, 'reports.val.emptySubject')
  if (subject.length > MAX_REPORT_SUBJECT) {
    return translate(locale, 'reports.val.longSubject', { max: MAX_REPORT_SUBJECT })
  }
  if (body.length === 0) return translate(locale, 'reports.val.emptyBody')
  if (body.length > MAX_REPORT_BODY) {
    return translate(locale, 'reports.val.longBody', { max: MAX_REPORT_BODY })
  }
  const target = draft.targetUsername?.trim() ?? ''
  if (kind === 'player') {
    if (target.length === 0) return translate(locale, 'reports.val.emptyTarget')
    if (!isMinecraftName(target, rule)) {
      return translate(locale, 'reports.val.badTarget')
    }
  } else if (target.length > 0) {
    return translate(locale, 'reports.val.extraTarget')
  }
  return null
}

/** The name as typed, so Bedrock names like ".Kokochi7232" stay intact. */
export function normalizeReportKind(value: string): ReportKind | null {
  const kind = value.trim().toLowerCase()
  return kind === 'bug' || kind === 'player' || kind === 'other' ? kind : null
}

export function reportStatusLabel(status: string, locale: Locale = 'en'): string {
  if (status === 'open' || status === 'reviewed' || status === 'resolved' || status === 'dismissed') {
    return translate(locale, `reports.status.${status}`)
  }
  return status
}

export function reportKindLabel(kind: string, locale: Locale = 'en'): string {
  if (kind === 'bug' || kind === 'player' || kind === 'other') {
    return translate(locale, `reports.kind.${kind}`)
  }
  return kind
}
