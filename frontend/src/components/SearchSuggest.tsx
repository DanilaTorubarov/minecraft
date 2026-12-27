import { useMemo, useState } from 'react'
import { highlightSegments, rankFuzzyMatches } from '../lib/fuzzySearch'

export type SuggestItem = {
  id: string
  label: string
  meta?: string
}

export function HighlightedText({ text, query }: { text: string; query: string }) {
  const segments = useMemo(() => highlightSegments(text, query), [text, query])
  return (
    <>
      {segments.map((seg, i) =>
        seg.match ? (
          <mark key={i} className="aero-match">
            {seg.text}
          </mark>
        ) : (
          <span key={i}>{seg.text}</span>
        ),
      )}
    </>
  )
}

type Props = {
  query: string
  items: SuggestItem[]
  onSelect: (item: SuggestItem) => void
  maxItems?: number
  label?: string
  children: React.ReactNode
}

/**
 * Wraps a search input and displays an Oasis Aero autocomplete suggestion list
 * with highlighted matched characters and closest-match typo fallback.
 */
export default function SearchSuggest({
  query,
  items,
  onSelect,
  maxItems = 6,
  label = 'Suggestions',
  children,
}: Props) {
  const [focused, setFocused] = useState(false)
  const [activeIndex, setActiveIndex] = useState(0)

  const suggestions = useMemo(
    () => (query.trim() ? rankFuzzyMatches(query, items, (item) => item.label, maxItems) : []),
    [query, items, maxItems],
  )

  const show = focused && query.trim().length > 0 && suggestions.length > 0
  const safeIndex = suggestions.length > 0 ? Math.min(activeIndex, suggestions.length - 1) : 0

  return (
    <div
      className="aero-suggest-wrap"
      onFocus={() => setFocused(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
          setFocused(false)
        }
      }}
      onKeyDown={(e) => {
        if (!show) return
        if (e.key === 'ArrowDown') {
          e.preventDefault()
          setActiveIndex((i) => (i + 1) % suggestions.length)
        } else if (e.key === 'ArrowUp') {
          e.preventDefault()
          setActiveIndex((i) => (i - 1 + suggestions.length) % suggestions.length)
        } else if (e.key === 'Enter' && suggestions[safeIndex]) {
          e.preventDefault()
          onSelect(suggestions[safeIndex])
          setFocused(false)
        } else if (e.key === 'Escape') {
          setFocused(false)
        }
      }}
    >
      {children}
      {show && (
        <ul className="aero-suggest-list" role="listbox" aria-label={label}>
          {suggestions.map((item, idx) => (
            <li key={item.id} role="option" aria-selected={idx === safeIndex}>
              <button
                type="button"
                className={`aero-suggest-item${idx === safeIndex ? ' is-active' : ''}`}
                onMouseDown={(e) => {
                  // Prevent blur before click selects the suggestion.
                  e.preventDefault()
                }}
                onMouseEnter={() => setActiveIndex(idx)}
                onClick={() => {
                  onSelect(item)
                  setFocused(false)
                }}
              >
                <span className="aero-suggest-label">
                  <HighlightedText text={item.label} query={query} />
                </span>
                {item.meta && <span className="aero-suggest-meta">{item.meta}</span>}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
