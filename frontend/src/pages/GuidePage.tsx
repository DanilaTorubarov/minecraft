import { useState } from 'react'
import {
  ALL_GUIDE_STEP_IDS,
  GUIDE_COMMANDS,
  effectiveCompletedSteps,
  onboardingProgress,
  readOnboardingState,
  resetOnboardingState,
  toggleGuideStep,
  writeOnboardingState,
  type GuideCommandCategory,
  type GuideStepId,
  type OnboardingState,
} from '../lib/onboarding'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import guideIcon from '../assets/icons/vista-accessibility.png'

interface Props {
  linkedCount: number
  onOpenAccount: () => void
  onOpenPlayer: () => void
  onOpenMarket: () => void
  onOpenClan: () => void
  onOpenChat: () => void
  onOpenMap: () => void
  onOpenCasino: () => void
  onOpenLeaderboards: () => void
}

interface GuideStepSpec {
  id: GuideStepId
  title: string
  subtitle: string
  description: string
  commands: string[]
}

const STEP_SPECS: readonly GuideStepSpec[] = [
  {
    id: 'link',
    title: '1. Link your Minecraft account',
    subtitle: 'Sync statistics, inventory, web bank & parcel claims',
    description:
      'Open the Account window to generate a single-use 6-character code, then run the link command inside Minecraft after logging in.',
    commands: ['/website link <code>', '/website email'],
  },
  {
    id: 'private',
    title: '2. Claim & fuel a Protection Core',
    subtitle: 'Protect territory (up to 3 cores, 1×1 to 30×30 chunks)',
    description:
      'Unlock a Protection Core with /ps buy, place it to guard your base, and enter the 5-minute Mining Dimension (/mine) with Prospector Pickaxes (/minershop) to mine fuel crystals.',
    commands: ['/ps buy', '/ps gui', '/mine', '/minershop', '/home'],
  },
  {
    id: 'market',
    title: '3. Trade on Marketplace & claim Mail',
    subtitle: 'Safe cross-server listings & instant web delivery',
    description:
      'List items in-game with /sell <price>, browse deals on the web Marketplace or /ah, manage coins in /bank, and claim purchased parcels in Player Controls → Mail or /mail.',
    commands: ['/ah', '/sell <price>', '/bank', '/mail'],
  },
  {
    id: 'social',
    title: '4. Join Clans, Chat DMs & Live Map',
    subtitle: 'Real-time messages across Minecraft and the website',
    description:
      'Create or join a clan for shared treasury & diplomacy, whisper players between web Chat and in-game /tell (/r), toggle your HUD with /sb, and explore 3D terrain on Live Map.',
    commands: ['/clan create <tag> <name>', '/tell <player> <msg>', '/r <msg>', '/sb'],
  },
  {
    id: 'games',
    title: '5. Quests, Minigames & Leaderboards',
    subtitle: 'Earn starter coins and compete across the realm',
    description:
      'Complete guided starter chapters and daily contracts via /quests, try Lucky Chest, Minesweeper, and Minefall in Minigames, and climb server rankings in Leaderboard Tables.',
    commands: ['/quests', '/help', '/report bug <text>'],
  },
]

const CATEGORY_LABEL_KEYS: { id: 'all' | GuideCommandCategory; key: string }[] = [
  { id: 'all', key: 'guide.cat.all' },
  { id: 'basics', key: 'guide.cat.basics' },
  { id: 'privates', key: 'guide.cat.privates' },
  { id: 'economy', key: 'guide.cat.economy' },
  { id: 'clans', key: 'guide.cat.clans' },
  { id: 'chat', key: 'guide.cat.chat' },
]

export default function GuidePage({
  linkedCount,
  onOpenAccount,
  onOpenPlayer,
  onOpenMarket,
  onOpenClan,
  onOpenChat,
  onOpenMap,
  onOpenCasino,
  onOpenLeaderboards,
}: Props) {
  const { t } = useI18n()
  const [state, setState] = useState<OnboardingState>(() => readOnboardingState())
  const [category, setCategory] = useState<'all' | GuideCommandCategory>('all')
  const [copiedCmd, setCopiedCmd] = useState<string | null>(null)

  const completed = effectiveCompletedSteps(state, linkedCount)
  const progress = onboardingProgress(state, linkedCount)
  const visibleCommands = category === 'all'
    ? GUIDE_COMMANDS
    : GUIDE_COMMANDS.filter((entry) => entry.category === category)

  function updateState(next: OnboardingState) {
    setState(next)
    writeOnboardingState(next)
  }

  function handleToggle(id: GuideStepId) {
    playSound('click')
    updateState(toggleGuideStep(state, id))
  }

  function handleReset() {
    playSound('click')
    updateState(resetOnboardingState())
  }

  async function handleCopyCommand(cmd: string) {
    playSound('click')
    try {
      await navigator.clipboard.writeText(cmd)
      setCopiedCmd(cmd)
      window.setTimeout(() => {
        setCopiedCmd((cur) => (cur === cmd ? null : cur))
      }, 1800)
    } catch {
      // clipboard unsupported in this context
    }
  }

  function renderStepActions(id: GuideStepId) {
    switch (id) {
      case 'link':
        return (
          <button type="button" className="btn btn-primary" onClick={onOpenAccount}>
            {linkedCount > 0 ? 'View linked accounts' : 'Open Account to get code'}
          </button>
        )
      case 'private':
        return (
          <button type="button" className="btn btn-secondary" onClick={onOpenPlayer}>
            Open Player Controls
          </button>
        )
      case 'market':
        return (
          <>
            <button type="button" className="btn btn-secondary" onClick={onOpenMarket}>
              Open Marketplace
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenPlayer}>
              Open Mail & Inventory
            </button>
          </>
        )
      case 'social':
        return (
          <>
            <button type="button" className="btn btn-secondary" onClick={onOpenClan}>
              Open Clans
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenChat}>
              Open Chat
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenMap}>
              Open Live Map
            </button>
          </>
        )
      case 'games':
        return (
          <>
            <button type="button" className="btn btn-secondary" onClick={onOpenCasino}>
              Open Minigames
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenLeaderboards}>
              Open Leaderboards
            </button>
          </>
        )
    }
  }

  return (
    <div className="workspace stats-workspace">
      <main className="main" style={{ display: 'grid', gap: 18 }}>
        <header
          className="aero-card"
          style={{
            display: 'flex',
            flexWrap: 'wrap',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 14,
            padding: '16px 18px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 14, minWidth: 0 }}>
            <img
              src={guideIcon}
              alt=""
              style={{ width: 42, height: 42, objectFit: 'contain', flexShrink: 0 }}
            />
            <div>
              <h1 style={{ margin: 0, fontSize: 18, fontWeight: 700 }}>
                {t('guide.title')}
              </h1>
              <p className="muted" style={{ margin: '4px 0 0', fontSize: 13 }}>
                {t('guide.subtitle')}
              </p>
            </div>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span className="aero-badge" data-tone={progress.done === progress.total ? 'ok' : undefined}>
              {t('guide.progress', { done: progress.done, total: progress.total, percent: progress.percent })}
            </span>
            {(state.completedSteps.length > 0 || state.bannerDismissed) && (
              <button type="button" className="btn btn-quiet" onClick={handleReset}>
                {t('guide.reset')}
              </button>
            )}
          </div>
        </header>

        <div
          aria-label="Onboarding progress"
          style={{
            height: 8,
            borderRadius: 999,
            background: 'var(--surface-soft)',
            border: '1px solid var(--line)',
            overflow: 'hidden',
          }}
        >
          <div
            style={{
              width: `${progress.percent}%`,
              height: '100%',
              background: 'linear-gradient(90deg, #0ea5e9, #22c55e)',
              transition: 'width 200ms ease',
            }}
          />
        </div>

        <section aria-label="Onboarding checklist" style={{ display: 'grid', gap: 12 }}>
          {STEP_SPECS.map((step) => {
            const isAutoLinked = step.id === 'link' && linkedCount > 0
            const checked = completed.includes(step.id)
            return (
              <article
                key={step.id}
                className="aero-card"
                style={{
                  padding: '14px 16px',
                  display: 'grid',
                  gap: 10,
                  opacity: checked ? 0.92 : 1,
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 12 }}>
                  <div>
                    <h2 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>
                      {step.title}
                    </h2>
                    <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
                      {step.subtitle}
                    </div>
                  </div>
                  <label
                    style={{
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 6,
                      fontSize: 12,
                      fontWeight: 600,
                      cursor: isAutoLinked ? 'default' : 'pointer',
                      whiteSpace: 'nowrap',
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      disabled={isAutoLinked}
                      onChange={() => handleToggle(step.id)}
                    />
                    <span>{isAutoLinked ? t('guide.status.linked') : checked ? t('guide.status.done') : t('guide.status.markDone')}</span>
                  </label>
                </div>

                <p style={{ margin: 0, fontSize: 13, lineHeight: 1.5 }}>{step.description}</p>

                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                  {step.commands.map((cmd) => (
                    <button
                      key={cmd}
                      type="button"
                      className="btn btn-quiet"
                      onClick={() => { void handleCopyCommand(cmd) }}
                      title="Copy command"
                      style={{ fontFamily: 'monospace', fontSize: 12, padding: '3px 8px' }}
                    >
                      {copiedCmd === cmd ? `Copied: ${cmd}` : cmd}
                    </button>
                  ))}
                </div>

                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                  {renderStepActions(step.id)}
                </div>
              </article>
            )
          })}
        </section>

        <section
          aria-labelledby="guide-commands-heading"
          className="aero-card"
          style={{ padding: '16px', display: 'grid', gap: 12 }}
        >
          <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
            <div>
              <h2 id="guide-commands-heading" style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>
                {t('guide.commandsTitle', { count: ALL_GUIDE_STEP_IDS.length })}
              </h2>
              <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
                {t('guide.commandsSubtitle')}
              </p>
            </div>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
              {CATEGORY_LABEL_KEYS.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  className={category === item.id ? 'btn btn-primary' : 'btn btn-quiet'}
                  aria-pressed={category === item.id}
                  onClick={() => {
                    playSound('click')
                    setCategory(item.id)
                  }}
                  style={{ fontSize: 12, padding: '4px 10px' }}
                >
                  {t(item.key)}
                </button>
              ))}
            </div>
          </div>

          <div style={{ display: 'grid', gap: 8 }}>
            {visibleCommands.map((entry) => (
              <div
                key={entry.command}
                style={{
                  display: 'flex',
                  flexWrap: 'wrap',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  gap: 10,
                  padding: '8px 10px',
                  borderRadius: 8,
                  background: 'var(--surface-soft)',
                  border: '1px solid var(--line)',
                }}
              >
                <div style={{ minWidth: 0, flex: '1 1 260px' }}>
                  <code style={{ fontWeight: 700, fontSize: 13 }}>{entry.command}</code>
                  <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
                    {entry.summary}
                  </div>
                </div>
                <button
                  type="button"
                  className="btn btn-quiet"
                  onClick={() => { void handleCopyCommand(entry.command) }}
                  style={{ fontSize: 12, padding: '4px 10px', flexShrink: 0 }}
                >
                  {copiedCmd === entry.command ? t('guide.copied') : t('guide.copy')}
                </button>
              </div>
            ))}
          </div>
        </section>
      </main>
    </div>
  )
}
