// Pure, asset-free rich Markdown parser for the Oasis Aero news feed.
// Supports the exact subset shared across Web, Discord, and Telegram HTML:
// headings (# / ## / ###), bold (**), italic (* / _), underline (__),
// strikethrough (~~), spoilers (||), inline code (`), fenced code blocks (```),
// blockquotes (>), bullet lists (- / *), numbered lists (1.), horizontal rules (---),
// and safe http(s) links [label](url).

export type NewsInlineNode =
  | { type: 'text'; value: string }
  | { type: 'bold'; children: NewsInlineNode[] }
  | { type: 'italic'; children: NewsInlineNode[] }
  | { type: 'underline'; children: NewsInlineNode[] }
  | { type: 'strike'; children: NewsInlineNode[] }
  | { type: 'spoiler'; children: NewsInlineNode[] }
  | { type: 'code'; value: string }
  | { type: 'link'; href: string; label: string }

export type NewsBlockNode =
  | { type: 'heading'; level: 1 | 2 | 3; children: NewsInlineNode[] }
  | { type: 'paragraph'; children: NewsInlineNode[] }
  | { type: 'quote'; lines: NewsInlineNode[][] }
  | { type: 'codeblock'; lang: string; code: string }
  | { type: 'ul'; items: NewsInlineNode[][] }
  | { type: 'ol'; items: NewsInlineNode[][] }
  | { type: 'hr' }

export function isSafeHttpUrl(raw: string): boolean {
  const trimmed = raw.trim()
  if (!/^https?:\/\//i.test(trimmed)) return false
  if (/[\s<>"]/.test(trimmed)) return false
  try {
    const parsed = new URL(trimmed)
    return parsed.protocol === 'https:' || parsed.protocol === 'http:'
  } catch {
    return false
  }
}

export function parseNewsInline(input: string): NewsInlineNode[] {
  const out: NewsInlineNode[] = []
  let i = 0
  let buf = ''

  const flush = () => {
    if (buf.length > 0) {
      out.push({ type: 'text', value: buf })
      buf = ''
    }
  }

  const pushDelimited = (
    marker: string,
    nodeType: 'bold' | 'underline' | 'strike' | 'spoiler' | 'italic',
  ): boolean => {
    if (!input.startsWith(marker, i)) return false
    const start = i + marker.length
    if (start >= input.length || input[start] === ' ') return false
    const end = input.indexOf(marker, start)
    if (end === -1 || end === start) return false
    if (input[end - 1] === ' ') return false
    flush()
    const inner = input.slice(start, end)
    out.push({ type: nodeType, children: parseNewsInline(inner) })
    i = end + marker.length
    // "*word***" is a common typing slip: drop the extra closing asterisks
    // instead of printing them, but keep a run that opens the next emphasis.
    if (marker.startsWith('*')) {
      const surplus = /^\*+(?=$|[\s.,;:!?)\]»"'—-])/.exec(input.slice(i))
      if (surplus) i += surplus[0].length
    }
    return true
  }

  while (i < input.length) {
    // Inline code: `code`
    if (input[i] === '`') {
      const end = input.indexOf('`', i + 1)
      if (end !== -1 && end > i + 1) {
        flush()
        out.push({ type: 'code', value: input.slice(i + 1, end) })
        i = end + 1
        continue
      }
    }

    // Safe link: [label](https://...)
    if (input[i] === '[') {
      const closeBracket = input.indexOf(']', i + 1)
      if (closeBracket > i + 1 && input[closeBracket + 1] === '(') {
        const closeParen = input.indexOf(')', closeBracket + 2)
        if (closeParen > closeBracket + 2) {
          const label = input.slice(i + 1, closeBracket)
          const href = input.slice(closeBracket + 2, closeParen).trim()
          if (isSafeHttpUrl(href)) {
            flush()
            out.push({ type: 'link', href, label })
            i = closeParen + 1
            continue
          }
        }
      }
    }

    // Bold and italic together: ***text***
    const both = /^\*\*\*([^\s*](?:[^*]*[^\s*])?)\*\*\*(?!\*)/.exec(input.slice(i))
    if (both) {
      flush()
      out.push({ type: 'bold', children: [{ type: 'italic', children: parseNewsInline(both[1]) }] })
      i += both[0].length
      continue
    }

    // Two-character markers first so ** and __ win over * and _
    if (pushDelimited('**', 'bold')) continue
    if (pushDelimited('__', 'underline')) continue
    if (pushDelimited('~~', 'strike')) continue
    if (pushDelimited('||', 'spoiler')) continue
    if (pushDelimited('*', 'italic')) continue
    if (input[i] === '_' && (i === 0 || !/[A-Za-z0-9]/.test(input[i - 1]))) {
      const end = input.indexOf('_', i + 1)
      if (
        end > i + 1 &&
        input[i + 1] !== ' ' &&
        input[end - 1] !== ' ' &&
        (end + 1 >= input.length || !/[A-Za-z0-9]/.test(input[end + 1]))
      ) {
        flush()
        out.push({ type: 'italic', children: parseNewsInline(input.slice(i + 1, end)) })
        i = end + 1
        continue
      }
    }

    buf += input[i]
    i += 1
  }

  flush()
  return out
}

export function parseNewsMarkdown(raw: string): NewsBlockNode[] {
  const lines = raw.replace(/\r\n?/g, '\n').split('\n')
  const blocks: NewsBlockNode[] = []
  let i = 0

  while (i < lines.length) {
    const line = lines[i]
    const trimmed = line.trim()

    if (trimmed.length === 0) {
      i += 1
      continue
    }

    // Fenced code block
    if (trimmed.startsWith('```')) {
      const lang = trimmed.slice(3).trim()
      const codeLines: string[] = []
      i += 1
      while (i < lines.length && !lines[i].trim().startsWith('```')) {
        codeLines.push(lines[i])
        i += 1
      }
      if (i < lines.length && lines[i].trim().startsWith('```')) {
        i += 1
      }
      blocks.push({ type: 'codeblock', lang, code: codeLines.join('\n') })
      continue
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      blocks.push({ type: 'hr' })
      i += 1
      continue
    }

    // Headings
    const headingMatch = /^(#{1,3})\s+(.+)$/.exec(trimmed)
    if (headingMatch) {
      const level = headingMatch[1].length as 1 | 2 | 3
      blocks.push({ type: 'heading', level, children: parseNewsInline(headingMatch[2].trim()) })
      i += 1
      continue
    }

    // Blockquote
    if (trimmed.startsWith('>')) {
      const quoteLines: NewsInlineNode[][] = []
      while (i < lines.length && lines[i].trim().startsWith('>')) {
        const content = lines[i].trim().replace(/^>\s?/, '')
        quoteLines.push(parseNewsInline(content))
        i += 1
      }
      blocks.push({ type: 'quote', lines: quoteLines })
      continue
    }

    // Bullet list
    if (/^[-*]\s+/.test(trimmed)) {
      const items: NewsInlineNode[][] = []
      while (i < lines.length && /^[-*]\s+/.test(lines[i].trim())) {
        items.push(parseNewsInline(lines[i].trim().replace(/^[-*]\s+/, '')))
        i += 1
      }
      blocks.push({ type: 'ul', items })
      continue
    }

    // Numbered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: NewsInlineNode[][] = []
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(parseNewsInline(lines[i].trim().replace(/^\d+\.\s+/, '')))
        i += 1
      }
      blocks.push({ type: 'ol', items })
      continue
    }

    // Paragraph (consecutive non-block lines joined with spaces or soft line breaks)
    const paraLines: string[] = []
    while (i < lines.length) {
      const cur = lines[i]
      const curTrim = cur.trim()
      if (
        curTrim.length === 0 ||
        curTrim.startsWith('```') ||
        curTrim.startsWith('>') ||
        /^#{1,3}\s+/.test(curTrim) ||
        /^[-*]\s+/.test(curTrim) ||
        /^\d+\.\s+/.test(curTrim) ||
        /^(-{3,}|\*{3,}|_{3,})$/.test(curTrim)
      ) {
        break
      }
      paraLines.push(cur)
      i += 1
    }
    const children: NewsInlineNode[] = []
    paraLines.forEach((pLine, idx) => {
      if (idx > 0) children.push({ type: 'text', value: '\n' })
      children.push(...parseNewsInline(pLine))
    })
    blocks.push({ type: 'paragraph', children })
  }

  return blocks
}
