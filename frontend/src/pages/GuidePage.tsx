import { useState, type ReactNode } from 'react'
import {
  GUIDE_COMMANDS,
  GUIDE_STEPS,
  GUIDE_TOPICS,
  commandLabel,
  commandToCopy,
  effectiveCompletedSteps,
  onboardingProgress,
  readOnboardingState,
  resetOnboardingState,
  toggleGuideStep,
  writeOnboardingState,
  type GuideAction,
  type GuideCommandCategory,
  type GuideEntry,
  type GuideStepId,
  type OnboardingState,
} from '../lib/onboarding'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import JoinGuide from '../components/JoinGuide'
import WindowToolbar from '../components/WindowToolbar'
import { formatNumber } from '../lib/i18n'
import { UNKNOWN, crystalHours, fullTank, ruleVars, type GameRules } from '../lib/rules'
import { useGameRules } from '../lib/useGameRules'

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

const TABS = ['start', 'topics', 'commands'] as const
type Tab = (typeof TABS)[number]

const CATEGORIES: readonly ('all' | GuideCommandCategory)[] = [
  'all', 'basics', 'travel', 'privates', 'mine', 'economy', 'clans', 'chat',
]

/** Text between backticks is a command. */
function withCommands(text: string): ReactNode[] {
  return text.split('`').map((part, index) => (index % 2 === 1 ? <code key={index}>{part}</code> : part))
}

/** Zone sizes in blocks: a row per number of linked cores, a column per crystal level. */
function SizeTable({ title, radius }: { title: string; radius: GameRules['fuel']['radius_on_map'] | undefined }) {
  const { t } = useI18n()
  return (
    <table className="guide-sizes">
      <caption>{title}</caption>
      <thead>
        <tr>
          <th scope="col">{t('guide.sizesCores')}</th>
          {[1, 2, 3, 4].map((level) => <th key={level} scope="col">{t('guide.sizesLevel', { level })}</th>)}
        </tr>
      </thead>
      <tbody>
        {[1, 2, 3].map((cores) => (
          <tr key={cores}>
            <th scope="row">{cores}</th>
            {[0, 1, 2, 3].map((level) => {
              const blocks = radius?.[cores - 1]?.[level]
              return <td key={level}>{blocks === undefined ? UNKNOWN : `${blocks * 2}×${blocks * 2}`}</td>
            })}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

/** How long a crystal of each level burns and how much of it a private can store. */
function FuelTable({ rules }: { rules: GameRules | null }) {
  const { locale, t } = useI18n()
  const tanks = [1, 2, 3, 4].map((level) => fullTank(rules, level))
  const sum = (pick: (tank: { crystals: number; days: number }) => number) =>
    tanks.reduce<number | null>((total, tank) => (total === null || !tank ? null : total + pick(tank)), 0)
  const days = (value: number | null | undefined) => (value == null ? UNKNOWN : t('guide.fuelDays', { days: formatNumber(locale, value) }))
  return (
    <table className="guide-sizes">
      <thead>
        <tr>
          <th scope="col">{t('guide.fuelCrystal')}</th>
          <th scope="col">{t('guide.fuelOne')}</th>
          <th scope="col">{t('guide.fuelFull')}</th>
          <th scope="col">{t('guide.fuelLasts')}</th>
        </tr>
      </thead>
      <tbody>
        {tanks.map((tank, index) => (
          <tr key={index}>
            <th scope="row">{t(`privates.crystal.${index + 1}`)} <span style={{ whiteSpace: 'nowrap' }}>({t('guide.sizesLevel', { level: index + 1 })})</span></th>
            <td>{t('guide.fuelHours', { hours: crystalHours(rules, index + 1) })}</td>
            <td>{tank ? formatNumber(locale, tank.crystals) : UNKNOWN}</td>
            <td>{days(tank?.days)}</td>
          </tr>
        ))}
        <tr>
          <th scope="row">{t('guide.fuelAll')}</th>
          <td>—</td>
          <td>{sum((tank) => tank.crystals) ?? UNKNOWN}</td>
          <td><strong>{days(sum((tank) => tank.days))}</strong></td>
        </tr>
      </tbody>
    </table>
  )
}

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
  const { locale, t } = useI18n()
  const ru = locale === 'ru'
  const rules = useGameRules()
  const vars = ruleVars(rules, locale)
  const [state, setState] = useState<OnboardingState>(() => readOnboardingState())
  const [tab, setTab] = useState<Tab>('start')
  const [openTopic, setOpenTopic] = useState<string | null>(null)
  // null: the first unfinished step is open, so ticking one moves on to the next.
  const [openStep, setOpenStep] = useState<string | null>(null)
  const [category, setCategory] = useState<'all' | GuideCommandCategory>('all')
  const [query, setQuery] = useState('')
  const [copied, setCopied] = useState<string | null>(null)

  const completed = effectiveCompletedSteps(state, linkedCount)
  const progress = onboardingProgress(state, linkedCount)
  const currentStep = openStep ?? GUIDE_STEPS.find((step) => !completed.includes(step.id))?.id ?? ''
  const q = query.trim().toLowerCase()
  const visibleCommands = GUIDE_COMMANDS.filter((entry) => {
    if (category !== 'all' && entry.category !== category) return false
    return !q || `${entry.command} ${t(`guide.cmd.${entry.id}`, vars)}`.toLowerCase().includes(q)
  })

  const openers: Record<GuideAction, () => void> = {
    account: onOpenAccount,
    player: onOpenPlayer,
    market: onOpenMarket,
    clan: onOpenClan,
    chat: onOpenChat,
    map: onOpenMap,
    casino: onOpenCasino,
    leaderboards: onOpenLeaderboards,
  }

  function updateState(next: OnboardingState) {
    playSound('click')
    setState(next)
    setOpenStep(null)
    writeOnboardingState(next)
  }

  async function handleCopy(id: string, command: string) {
    playSound('click')
    try {
      await navigator.clipboard.writeText(commandToCopy(command))
      setCopied(id)
      window.setTimeout(() => setCopied((current) => (current === id ? null : current)), 1800)
    } catch {
      // clipboard unsupported in this context
    }
  }

  function renderCommands(ids: readonly string[]) {
    return (
      <ul className="guide-commands">
        {ids.map((id) => {
          const entry = GUIDE_COMMANDS.find((item) => item.id === id)
          if (!entry) return null
          const label = commandLabel(entry.command, ru)
          return (
            <li key={id}>
              <div>
                <code>{label}</code>
                <span>{t(`guide.cmd.${id}`, vars)}</span>
              </div>
              <button
                type="button"
                className="btn btn-quiet btn-sm"
                aria-label={t('guide.copyAria', { cmd: label })}
                onClick={() => { void handleCopy(id, entry.command) }}
              >
                {copied === id ? t('guide.copied') : t('guide.copy')}
              </button>
            </li>
          )
        })}
      </ul>
    )
  }

  /** The inside of a step or a topic: what it is, what to do, good to know, commands, windows. */
  function renderBody(kind: 'step' | 'topic', entry: GuideEntry) {
    const lines = (part: string) => t(`guide.${kind}.${entry.id}.${part}`, vars).split('\n')
    return (
      <div className="guide-body" id={`guide-${kind}-${entry.id}`}>
        <p>{withCommands(lines('what')[0])}</p>
        <h3>{t('guide.how')}</h3>
        <ol>{lines('how').map((line) => <li key={line}>{withCommands(line)}</li>)}</ol>
        {kind === 'topic' && (
          <>
            <h3>{t('guide.tips')}</h3>
            <ul className="guide-tips">{lines('tips').map((line) => <li key={line}>{withCommands(line)}</li>)}</ul>
          </>
        )}
        {kind === 'topic' && entry.id === 'privates' && (
          <>
            <h3>{t('guide.fuel')}</h3>
            <p>{t('guide.fuelHint')}</p>
            <FuelTable rules={rules} />
            <h3>{t('guide.sizes')}</h3>
            <p>{t('guide.sizesHint')}</p>
            <SizeTable title={t('guide.sizesOnMap')} radius={rules?.fuel.radius_on_map} />
            <SizeTable title={t('guide.sizesOffMap')} radius={rules?.fuel.radius_off_map} />
          </>
        )}
        {entry.commands.length > 0 && (
          <>
            <h3>{t('guide.commands')}</h3>
            {renderCommands(entry.commands)}
          </>
        )}
        {entry.actions.length > 0 && (
          <div className="btn-row">
            {entry.actions.map((action) => (
              <button key={action} type="button" className="btn btn-secondary" onClick={openers[action]}>
                {t(`guide.open.${action}`)}
              </button>
            ))}
          </div>
        )}
      </div>
    )
  }

  function renderHead(kind: 'step' | 'topic', id: string, note: string, isOpen: boolean, toggle: () => void, lead?: ReactNode) {
    return (
      <button
        type="button"
        className="guide-head"
        aria-expanded={isOpen}
        aria-controls={isOpen ? `guide-${kind}-${id}` : undefined}
        onClick={() => { playSound('click'); toggle() }}
      >
        {lead}
        <span className="guide-head-text">
          <strong>{t(`guide.${kind}.${id}.title`)}</strong>
          {!(isOpen && kind === 'step') && <span>{note}</span>}
        </span>
        <span className="guide-arrow" aria-hidden="true" />
      </button>
    )
  }

  return (
    <div className="workspace stats-workspace">
      <main className="main guide-page">
        <WindowToolbar
          title={t('guide.title')}
          status={t('guide.subtitle')}
          tabs={
            <div className="aero-tabs" role="tablist" aria-label={t('guide.tabs')}>
              {TABS.map((id) => (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  className="aero-tab"
                  aria-selected={tab === id}
                  onClick={() => { playSound('click'); setTab(id) }}
                >
                  {t(`guide.tab.${id}`)}
                </button>
              ))}
            </div>
          }
        />

        {tab === 'start' && (
          <>
            <JoinGuide />
            <p className="guide-intro">{t('guide.startIntro')}</p>
            <div className="guide-progress">
              <div
                className="aqua-meter"
                role="progressbar"
                aria-label={t('guide.progressAria')}
                aria-valuemin={0}
                aria-valuemax={progress.total}
                aria-valuenow={progress.done}
              >
                <span style={{ width: `${progress.percent}%` }} />
              </div>
              <span className="muted">{t('guide.progress', { done: progress.done, total: progress.total, percent: progress.percent })}</span>
              {state.completedSteps.length > 0 && (
                <button type="button" className="btn btn-quiet btn-sm" onClick={() => updateState({ ...resetOnboardingState(), bannerDismissed: state.bannerDismissed })}>
                  {t('guide.reset')}
                </button>
              )}
            </div>
            <div className="guide-list">
              {GUIDE_STEPS.map((step, index) => {
                const done = completed.includes(step.id)
                const linked = step.id === 'link' && linkedCount > 0
                const isOpen = currentStep === step.id
                return (
                  <section key={step.id} data-done={done}>
                    {renderHead(
                      'step',
                      step.id,
                      done ? t(linked ? 'guide.status.linked' : 'guide.status.done') : t(`guide.step.${step.id}.what`, vars),
                      isOpen,
                      () => setOpenStep(isOpen ? '' : step.id),
                      <span className="guide-number" aria-hidden="true">{index + 1}</span>,
                    )}
                    {isOpen && (
                      <>
                        {renderBody('step', step)}
                        <label className="guide-done">
                          <input
                            type="checkbox"
                            checked={done}
                            disabled={linked}
                            onChange={() => updateState(toggleGuideStep(state, step.id as GuideStepId))}
                          />
                          <span>{t(linked ? 'guide.status.linked' : done ? 'guide.status.done' : 'guide.status.markDone')}</span>
                        </label>
                      </>
                    )}
                  </section>
                )
              })}
            </div>
          </>
        )}

        {tab === 'topics' && (
          <>
            <p className="guide-intro">{t('guide.topicsIntro')}</p>
            <div className="guide-list">
              {GUIDE_TOPICS.map((topic) => {
                const isOpen = openTopic === topic.id
                return (
                  <section key={topic.id}>
                    {renderHead('topic', topic.id, t(`guide.topic.${topic.id}.short`), isOpen, () => setOpenTopic(isOpen ? null : topic.id))}
                    {isOpen && renderBody('topic', topic)}
                  </section>
                )
              })}
            </div>
          </>
        )}

        {tab === 'commands' && (
          <>
            <p className="guide-intro">{t('guide.commandsHint')}</p>
            <input
              type="search"
              className="toolbar-search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t('guide.search')}
              aria-label={t('guide.search')}
            />
            <div className="segmented">
              {CATEGORIES.map((id) => (
                <button
                  key={id}
                  type="button"
                  className={`stats-filter-pill${category === id ? ' is-active' : ''}`}
                  aria-pressed={category === id}
                  onClick={() => { playSound('click'); setCategory(id) }}
                >
                  {t(`guide.cat.${id}`)}
                </button>
              ))}
            </div>
            {visibleCommands.length === 0
              ? <p className="muted">{t('guide.noResults')}</p>
              : renderCommands(visibleCommands.map((entry) => entry.id))}
          </>
        )}
      </main>
    </div>
  )
}
