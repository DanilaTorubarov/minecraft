import { useState } from 'react'
import steveHeadIcon from '../assets/skins/steve-head.png'
import { displayPlayerName } from '../lib/playerName'
import { playerHeadSrc } from '../lib/playerSkin'
import { useI18n } from '../lib/useI18n'

/** Use the server-selected texture, falling back to the official Steve head when missing or unavailable. */
export default function PlayerHead({ username, textureHash }: { username: string; textureHash?: string | null }) {
  const { t } = useI18n()
  const [failedHash, setFailedHash] = useState<string | null>(null)
  const src = playerHeadSrc(textureHash, failedHash, steveHeadIcon)
  return <img className="player-head" src={src} alt="" title={t('playerHead.title', { name: displayPlayerName(username) })} referrerPolicy="no-referrer" onError={() => { if (textureHash) setFailedHash(textureHash) }} />
}
