// Pure, asset-free helpers for the players & bug reports system.
// No DOM/Vite assets — `node --test` loads this module directly.

import { translate, type Locale } from './i18n.ts'

export type ReportKind = 'bug' | 'player' | 'other'
export type ReportStatus = 'open' | 'reviewed' | 'resolved' | 'dismissed'
export type ReportSource = 'web' | 'game' | 'discord' | 'telegram'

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

export function sanitizeReportSubject(raw: string): string {
  return raw.trim().replace(/\s+/g, ' ')
}

export function sanitizeReportBody(raw: string): string {
  const normalized = raw.replace(/\r\n?/g, '\n')
  const lines: string[] = []
  let prevEmpty = false
  for (const line of normalized.split('\n')) {
    const cleanLine = line.trim().replace(/\s+/g, ' ')
    if (cleanLine.length === 0) {
      if (lines.length > 0 && !prevEmpty) {
        lines.push('')
        prevEmpty = true
      }
    } else {
      lines.push(cleanLine)
      prevEmpty = false
    }
  }
  while (lines.length > 0 && lines[lines.length - 1] === '') {
    lines.pop()
  }
  return lines.join('\n')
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
  const subject = sanitizeReportSubject(draft.subject)
  const body = sanitizeReportBody(draft.body)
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

export function reportSourceLabel(source: string, locale: Locale = 'en'): string {
  if (source === 'web') return translate(locale, 'reports.sourceWeb')
  if (source === 'game') return translate(locale, 'reports.sourceGame')
  if (source === 'discord') return translate(locale, 'reports.sourceDiscord')
  if (source === 'telegram') return translate(locale, 'reports.sourceTelegram')
  return source
}
