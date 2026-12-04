import { useState } from 'react'
import steveHeadIcon from '../assets/skins/steve-head.png'
import { displayPlayerName } from '../lib/playerName'
import { playerHeadSrc } from '../lib/playerSkin'

/** Use the server-selected texture, falling back to the official Steve head when missing or unavailable. */
export default function PlayerHead({ username, textureHash }: { username: string; textureHash?: string | null }) {
  const [failedHash, setFailedHash] = useState<string | null>(null)
  const src = playerHeadSrc(textureHash, failedHash, steveHeadIcon)
  return <img className="player-head" src={src} alt="" title={`${displayPlayerName(username)} player app`} referrerPolicy="no-referrer" onError={() => { if (textureHash) setFailedHash(textureHash) }} />
}
