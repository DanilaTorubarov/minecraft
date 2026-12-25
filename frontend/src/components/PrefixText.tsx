import type { CSSProperties } from 'react'
import { prefixColors, type PrefixLook } from '../lib/prefixStyle'

/** A role prefix drawn the way the game draws it: plain, gradient or moving. */
export default function PrefixText({ text, look }: { text: string; look: PrefixLook }) {
  const { from, to } = prefixColors(look)
  return (
    <span
      className="prefix-text"
      data-animation={look.animation}
      style={{ '--prefix-from': from, '--prefix-to': to } as CSSProperties}
    >
      {text}
    </span>
  )
}
