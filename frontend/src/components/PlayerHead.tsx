import { useState } from 'react'
import steveHeadIcon from '../assets/skins/steve-head.png'
import { displayPlayerName } from '../lib/playerName'
import { playerHeadSrc } from '../lib/playerSkin'

const FAILED_HEAD_HASHES = new Set<string>()

/** Use the server-selected texture, falling back to the official Steve head when missing or unavailable. */
export default function PlayerHead({ username, textureHash }: { username: string; textureHash?: string | null }) {
  const [failedHash, setFailedHash] = useState<string | null>(() =>
    textureHash && FAILED_HEAD_HASHES.has(textureHash) ? textureHash : null,
  )
  const effectiveFailed = failedHash ?? (textureHash && FAILED_HEAD_HASHES.has(textureHash) ? textureHash : null)
  const src = playerHeadSrc(textureHash, effectiveFailed, steveHeadIcon)
  return (
    <img
      className="player-head"
      src={src}
      alt=""
      title={`${displayPlayerName(username)} player app`}
      loading="lazy"
      decoding="async"
      referrerPolicy="no-referrer"
      onError={() => {
        if (textureHash) {
          FAILED_HEAD_HASHES.add(textureHash)
          setFailedHash(textureHash)
        }
      }}
    />
  )
}
