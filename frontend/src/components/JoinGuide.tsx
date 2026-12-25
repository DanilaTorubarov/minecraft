import { useState } from 'react'
import channelIcon from '../assets/icons/vista-sticky-notes.webp'
import chatIcon from '../assets/icons/vista-messenger.webp'
import discordIcon from '../assets/icons/vista-collab.webp'
import { BEDROCK_PORT, SERVER_ADDRESS, SOCIAL_LINKS, type SocialId } from '../lib/community'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'

const SOCIAL_ICONS: Record<SocialId, string> = { discord: discordIcon, channel: channelIcon, chat: chatIcon }

const STEPS = ['open', 'add', 'password'] as const

/** How to get into the game, and where the community is. Needs no account. */
function JoinGuide({ formLink = false }: { formLink?: boolean }) {
  const { t } = useI18n()
  const [copied, setCopied] = useState(false)

  async function copyAddress() {
    playSound('click')
    try {
      await navigator.clipboard.writeText(SERVER_ADDRESS)
      setCopied(true)
      window.setTimeout(() => setCopied(false), 1800)
    } catch {
      // The address stays selectable when the browser refuses the clipboard.
    }
  }

  return (
    <section className="join-guide" aria-labelledby="join-guide-title">
      <h2 id="join-guide-title">{t('join.title')}</h2>
      {formLink && (
        <button
          type="button"
          className="btn btn-quiet join-to-form"
          onClick={() => {
            const form = document.getElementById('main-content')
            form?.scrollIntoView({ block: 'start' })
            form?.focus({ preventScroll: true })
          }}
        >
          {t('join.toForm')}
        </button>
      )}
      <div className="join-address">
        <span>{t('join.address')}</span>
        <code>{SERVER_ADDRESS}</code>
        <button type="button" className="btn btn-primary" onClick={() => { void copyAddress() }}>
          {copied ? t('guide.copied') : t('join.copy')}
        </button>
        <span className="visually-hidden" role="status">{copied ? t('guide.copied') : ''}</span>
      </div>
      <h3>{t('join.social')}</h3>
      <ul className="join-social">
        {SOCIAL_LINKS.map(({ id, url }) => (
          <li key={id}>
            <a href={url} target="_blank" rel="noopener noreferrer">
              <img src={SOCIAL_ICONS[id]} alt="" />
              <strong>{t(`join.${id}`)}</strong>
            </a>
          </li>
        ))}
      </ul>
      <ol className="join-steps">
        {STEPS.map((id, index) => (
          <li key={id}>
            <span className="guide-number" aria-hidden="true">{index + 1}</span>
            <div>
              <strong>{t(`join.${id}.title`)}</strong>
              {t(`join.${id}.body`, { address: SERVER_ADDRESS, port: BEDROCK_PORT }).split('\n').map((line) => (
                <p key={line}>{line.split('`').map((part, i) => (i % 2 ? <code key={i}>{part}</code> : part))}</p>
              ))}
            </div>
          </li>
        ))}
      </ol>
    </section>
  )
}

export default JoinGuide
