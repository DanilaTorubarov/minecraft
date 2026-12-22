import { Fragment, useMemo, useState } from 'react'
import { parseNewsMarkdown, type NewsInlineNode } from '../lib/newsMarkdown'

function SpoilerSpan({ children }: { children: React.ReactNode }) {
  const [revealed, setRevealed] = useState(false)
  return (
    <span
      role="button"
      tabIndex={0}
      className="news-spoiler"
      data-revealed={revealed ? 'true' : 'false'}
      onClick={() => setRevealed((v) => !v)}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault()
          setRevealed((v) => !v)
        }
      }}
    >
      {children}
    </span>
  )
}

function renderInline(nodes: NewsInlineNode[], keyPrefix: string): React.ReactNode[] {
  return nodes.map((node, index) => {
    const key = `${keyPrefix}-${index}`
    switch (node.type) {
      case 'text':
        if (node.value === '\n') return <br key={key} />
        return <Fragment key={key}>{node.value}</Fragment>
      case 'bold':
        return <strong key={key}>{renderInline(node.children, key)}</strong>
      case 'italic':
        return <em key={key}>{renderInline(node.children, key)}</em>
      case 'underline':
        return <u key={key}>{renderInline(node.children, key)}</u>
      case 'strike':
        return <s key={key}>{renderInline(node.children, key)}</s>
      case 'spoiler':
        return <SpoilerSpan key={key}>{renderInline(node.children, key)}</SpoilerSpan>
      case 'code':
        return <code key={key} className="news-inline-code">{node.value}</code>
      case 'link':
        return (
          <a key={key} href={node.href} target="_blank" rel="noopener noreferrer" className="news-link">
            {node.label}
          </a>
        )
    }
  })
}

export default function RichNewsBody({ content }: { content: string }) {
  const blocks = useMemo(() => parseNewsMarkdown(content), [content])

  return (
    <div className="news-body">
      {blocks.map((block, index) => {
        const key = `b-${index}`
        switch (block.type) {
          case 'heading':
            if (block.level === 1) return <h2 key={key} className="news-h1">{renderInline(block.children, key)}</h2>
            if (block.level === 2) return <h3 key={key} className="news-h2">{renderInline(block.children, key)}</h3>
            return <h4 key={key} className="news-h3">{renderInline(block.children, key)}</h4>
          case 'paragraph':
            return <p key={key} className="news-p">{renderInline(block.children, key)}</p>
          case 'quote':
            return (
              <blockquote key={key} className="news-quote">
                {block.lines.map((line, li) => (
                  <p key={`${key}-q-${li}`} style={{ margin: 0 }}>
                    {line.length > 0 ? renderInline(line, `${key}-q-${li}`) : <br />}
                  </p>
                ))}
              </blockquote>
            )
          case 'codeblock':
            return (
              <pre key={key} className="news-code" data-lang={block.lang || undefined}>
                <code>{block.code}</code>
              </pre>
            )
          case 'ul':
            return (
              <ul key={key} className="news-list">
                {block.items.map((item, li) => (
                  <li key={`${key}-li-${li}`}>{renderInline(item, `${key}-li-${li}`)}</li>
                ))}
              </ul>
            )
          case 'ol':
            return (
              <ol key={key} className="news-list">
                {block.items.map((item, li) => (
                  <li key={`${key}-li-${li}`}>{renderInline(item, `${key}-li-${li}`)}</li>
                ))}
              </ol>
            )
          case 'hr':
            return <hr key={key} className="news-hr" />
        }
      })}
    </div>
  )
}
