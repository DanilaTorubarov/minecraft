// Pure, asset-free helpers for the players & bug reports system.
// No imports — `node --test` loads this module directly.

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
): string | null {
  const kind = draft.kind.trim().toLowerCase()
  if (kind !== 'bug' && kind !== 'player' && kind !== 'other') {
    return 'Pick what the report is about.'
  }
  const subject = draft.subject.trim()
  const body = draft.body.trim()
  if (subject.length === 0) return 'The report needs a short title.'
  if (subject.length > MAX_REPORT_SUBJECT) {
    return `Keep the title under ${MAX_REPORT_SUBJECT} characters.`
  }
  if (body.length === 0) return 'Describe what happened.'
  if (body.length > MAX_REPORT_BODY) {
    return `Keep the description under ${MAX_REPORT_BODY} characters.`
  }
  const target = draft.targetUsername?.trim() ?? ''
  if (kind === 'player') {
    if (target.length === 0) return 'Name the player you are reporting.'
    if (!isMinecraftName(target, rule)) {
      return 'That does not look like a Minecraft name.'
    }
  } else if (target.length > 0) {
    return 'A named player only belongs to a player report.'
  }
  return null
}

/** The name as typed, so Bedrock names like ".Kokochi7232" stay intact. */
export function normalizeReportKind(value: string): ReportKind | null {
  const kind = value.trim().toLowerCase()
  return kind === 'bug' || kind === 'player' || kind === 'other' ? kind : null
}

export function reportStatusLabel(status: string): string {
  return REPORT_STATUS_LABEL[status as ReportStatus] ?? status
}

export function reportKindLabel(kind: string): string {
  return REPORT_KIND_LABEL[kind as ReportKind] ?? kind
}
