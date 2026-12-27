/**
 * Case-insensitive, typo-tolerant fuzzy search and match highlighting.
 * Pure TypeScript (no asset/DOM imports) so Node unit tests can import it directly.
 */

export type HighlightSegment = {
  text: string
  match: boolean
}

export function normalizeQuery(input: string): string {
  const trimmed = input.trim().toLowerCase()
  return trimmed.replace(/^\.+/, '')
}

function damerauLevenshtein(a: string, b: string): number {
  const m = a.length
  const n = b.length
  if (m === 0) return n
  if (n === 0) return m

  const dp: number[][] = Array.from({ length: m + 1 }, () => new Array<number>(n + 1).fill(0))
  for (let i = 0; i <= m; i++) dp[i][0] = i
  for (let j = 0; j <= n; j++) dp[0][j] = j

  for (let i = 1; i <= m; i++) {
    for (let j = 1; j <= n; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1
      let val = Math.min(
        dp[i - 1][j] + 1,
        dp[i][j - 1] + 1,
        dp[i - 1][j - 1] + cost,
      )
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        val = Math.min(val, dp[i - 2][j - 2] + 1)
      }
      dp[i][j] = val
    }
  }
  return dp[m][n]
}

function bestWindowDistance(needle: string, haystack: string): number {
  const n = needle.length
  const h = haystack.length
  if (h <= n) return damerauLevenshtein(needle, haystack)
  let best = damerauLevenshtein(needle, haystack)
  const winMin = Math.max(1, n - 1)
  const winMax = Math.min(h, n + 1)
  for (let w = winMin; w <= winMax; w++) {
    for (let start = 0; start + w <= h; start++) {
      const d = damerauLevenshtein(needle, haystack.slice(start, start + w))
      if (d < best) {
        best = d
        if (best === 0) return 0
      }
    }
  }
  return best
}

function subsequenceGapScore(needle: string, haystack: string): number | null {
  let ni = 0
  let first = -1
  let last = -1
  for (let hi = 0; hi < haystack.length && ni < needle.length; hi++) {
    if (haystack[hi] === needle[ni]) {
      if (first === -1) first = hi
      last = hi
      ni++
    }
  }
  if (ni < needle.length) return null
  const span = last - first + 1
  return Math.max(0, span - needle.length)
}

/**
 * Higher score = better match. Always returns a finite number >= 0 for non-empty candidates
 * so callers can always suggest the closest match even on typos.
 */
export function fuzzyScore(rawQuery: string, rawCandidate: string): number {
  const q = normalizeQuery(rawQuery)
  const c = normalizeQuery(rawCandidate)
  if (!q) return 1
  if (!c) return 0
  if (c === q) return 10_000
  if (c.startsWith(q)) return 8_000 - Math.min(500, c.length - q.length)

  const subIdx = c.indexOf(q)
  if (subIdx !== -1) return 6_000 - Math.min(500, subIdx * 8 + (c.length - q.length))

  const subGap = subsequenceGapScore(q, c)
  const editDist = bestWindowDistance(q, c)
  const maxLen = Math.max(q.length, 1)
  const editSimilarity = Math.max(0, 1 - editDist / maxLen)

  if (subGap !== null) {
    return 3_000 + Math.round(editSimilarity * 1_000) - Math.min(500, subGap * 12)
  }

  // Typo fallback: always positive-ordered by similarity (closer edit distance ranks higher).
  return Math.max(1, Math.round(editSimilarity * 2_000) - Math.min(100, c.length))
}

/**
 * Ranks items by fuzzy similarity (case-insensitive).
 * Never returns an empty list when `items` is non-empty.
 */
export function rankFuzzyMatches<T>(
  query: string,
  items: readonly T[],
  getLabel: (item: T) => string,
  limit?: number,
): T[] {
  if (items.length === 0) return []
  const q = normalizeQuery(query)
  if (!q) {
    return limit != null ? items.slice(0, limit) : items.slice()
  }

  const scored = items.map((item, idx) => ({
    item,
    idx,
    score: fuzzyScore(q, getLabel(item)),
  }))

  scored.sort((a, b) => b.score - a.score || a.idx - b.idx)
  const sliced = limit != null ? scored.slice(0, limit) : scored
  return sliced.map((s) => s.item)
}

/**
 * Splits `text` into matched / unmatched segments for highlighting (case-insensitive).
 * Falls back to matching subsequence characters when there is no contiguous substring match.
 */
export function highlightSegments(text: string, rawQuery: string): HighlightSegment[] {
  const q = normalizeQuery(rawQuery)
  if (!q || !text) return [{ text, match: false }]

  const lower = text.toLowerCase()
  const idx = lower.indexOf(q)
  if (idx !== -1) {
    const out: HighlightSegment[] = []
    if (idx > 0) out.push({ text: text.slice(0, idx), match: false })
    out.push({ text: text.slice(idx, idx + q.length), match: true })
    if (idx + q.length < text.length) out.push({ text: text.slice(idx + q.length), match: false })
    return out
  }

  // Highlight matching characters in order when typing with a typo or skipping letters.
  const matched = new Array<boolean>(text.length).fill(false)
  let qi = 0
  for (let i = 0; i < lower.length && qi < q.length; i++) {
    if (lower[i] === q[qi]) {
      matched[i] = true
      qi++
    }
  }
  if (qi === 0) return [{ text, match: false }]

  const out: HighlightSegment[] = []
  let start = 0
  let cur = matched[0]
  for (let i = 1; i < text.length; i++) {
    if (matched[i] !== cur) {
      out.push({ text: text.slice(start, i), match: cur })
      start = i
      cur = matched[i]
    }
  }
  out.push({ text: text.slice(start), match: cur })
  return out
}
