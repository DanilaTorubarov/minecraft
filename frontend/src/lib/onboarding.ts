export type GuideStepId = 'link' | 'quests' | 'home' | 'private' | 'mine'

export type GuideCommandCategory =
  | 'basics'
  | 'travel'
  | 'privates'
  | 'mine'
  | 'economy'
  | 'clans'
  | 'chat'

export interface GuideCommandEntry {
  id: string
  command: string
  category: GuideCommandCategory
}

export interface OnboardingState {
  bannerDismissed: boolean
  completedSteps: GuideStepId[]
}

export const ALL_GUIDE_STEP_IDS: readonly GuideStepId[] = [
  'link',
  'quests',
  'home',
  'private',
  'mine',
] as const

export const GUIDE_COMMANDS: readonly GuideCommandEntry[] = [
  { id: 'menu', command: '/menu', category: 'basics' },
  { id: 'help', command: '/help [topic]', category: 'basics' },
  { id: 'quests', command: '/quests', category: 'basics' },
  { id: 'website_link', command: '/website link <code>', category: 'basics' },
  { id: 'website_email', command: '/website email', category: 'basics' },
  { id: 'lang', command: '/lang [ru|en]', category: 'basics' },
  { id: 'report', command: '/report bug <text>', category: 'basics' },
  { id: 'report_reply', command: '/report reply <text>', category: 'basics' },

  { id: 'spawn', command: '/spawn', category: 'travel' },
  { id: 'back', command: '/back', category: 'travel' },
  { id: 'bed', command: '/bed', category: 'travel' },
  { id: 'rtp', command: '/rtp', category: 'travel' },
  { id: 'rtp_far', command: '/rtp far', category: 'travel' },

  { id: 'ps_gui', command: '/ps', category: 'privates' },
  { id: 'ps_buy', command: '/ps buy', category: 'privates' },
  { id: 'home', command: '/home [1-3]', category: 'privates' },
  { id: 'ps_list', command: '/ps list', category: 'privates' },
  { id: 'ps_border', command: '/ps border', category: 'privates' },
  { id: 'ps_add', command: '/ps add <player>', category: 'privates' },
  { id: 'ps_remove', command: '/ps remove <player>', category: 'privates' },
  { id: 'ps_info', command: '/ps info', category: 'privates' },
  { id: 'ps_claim', command: '/ps claim', category: 'privates' },

  { id: 'mine', command: '/mine', category: 'mine' },
  { id: 'mine_time', command: '/mine time', category: 'mine' },
  { id: 'mine_leave', command: '/mine leave', category: 'mine' },
  { id: 'minershop', command: '/minershop', category: 'mine' },
  { id: 'raid', command: '/raid', category: 'mine' },

  { id: 'bal', command: '/bal', category: 'economy' },
  { id: 'bank', command: '/bank', category: 'economy' },
  { id: 'ah', command: '/ah', category: 'economy' },
  { id: 'sell', command: '/sell <price> [price for stack]', category: 'economy' },
  { id: 'mail', command: '/mail', category: 'economy' },
  { id: 'services', command: '/services repair [confirm]', category: 'economy' },
  { id: 'casino', command: '/casino', category: 'economy' },

  { id: 'clan_create', command: '/clan create <tag> <name>', category: 'clans' },
  { id: 'clan_invite', command: '/clan invite <player>', category: 'clans' },
  { id: 'clan_join', command: '/clan join <tag>', category: 'clans' },
  { id: 'clan_leave', command: '/clan leave', category: 'clans' },
  { id: 'clan_sethome', command: '/clan sethome', category: 'clans' },
  { id: 'clan_home', command: '/clan home', category: 'clans' },
  { id: 'clan_bank', command: '/clan bank [deposit|withdraw <amount>]', category: 'clans' },
  { id: 'clan_info', command: '/clan info [tag]', category: 'clans' },
  { id: 'clan_relation', command: '/clan ally|war|neutral <tag>', category: 'clans' },
  { id: 'clan_chat', command: '/cc <message>', category: 'clans' },

  { id: 'tell', command: '/tell <player> <message>', category: 'chat' },
  { id: 'r', command: '/r <message>', category: 'chat' },
  { id: 'sb', command: '/sb', category: 'chat' },
  { id: 'actionbar', command: '/actionbar', category: 'chat' },
]

/** The placeholders inside a command, in the reader's language. */
const RU_PLACEHOLDERS: Record<string, string> = {
  '[topic]': '[тема]',
  '<code>': '<код>',
  '<text>': '<текст>',
  '<player>': '<игрок>',
  '<price>': '<цена>',
  '[price for stack]': '[цена за стак]',
  '<tag>': '<тег>',
  '[tag]': '[тег]',
  '<name>': '<название>',
  '<amount>': '<сумма>',
  '<message>': '<сообщение>',
}

export function commandLabel(command: string, ru: boolean): string {
  if (!ru) return command
  return Object.entries(RU_PLACEHOLDERS).reduce((text, [en, translated]) => text.replaceAll(en, translated), command)
}

/** The part of a command worth copying: everything before the first placeholder or choice. */
export function commandToCopy(command: string): string {
  const words = command.split(' ')
  const end = words.findIndex((word) => /[<[|]/.test(word))
  return end === -1 ? command : `${words.slice(0, end).join(' ')} `
}

export type GuideAction = 'account' | 'player' | 'market' | 'clan' | 'chat' | 'map' | 'casino' | 'leaderboards'

export interface GuideEntry {
  id: string
  /** Ids from GUIDE_COMMANDS. */
  commands: readonly string[]
  actions: readonly GuideAction[]
}

export const GUIDE_STEPS: readonly (GuideEntry & { id: GuideStepId })[] = [
  { id: 'link', commands: ['website_link'], actions: ['account'] },
  { id: 'quests', commands: ['quests', 'bal'], actions: [] },
  { id: 'home', commands: ['rtp', 'bed', 'spawn', 'back'], actions: ['map'] },
  { id: 'private', commands: ['ps_buy', 'ps_border'], actions: [] },
  { id: 'mine', commands: ['minershop', 'mine', 'mine_leave'], actions: [] },
]

export const GUIDE_TOPICS: readonly GuideEntry[] = [
  { id: 'money', commands: ['quests', 'bal'], actions: ['leaderboards'] },
  { id: 'travel', commands: ['spawn', 'back', 'bed', 'rtp', 'rtp_far'], actions: ['map'] },
  { id: 'spawn', commands: ['spawn'], actions: [] },
  { id: 'privates', commands: ['ps_gui', 'ps_buy', 'home', 'ps_list', 'ps_border', 'ps_add', 'ps_remove', 'ps_info', 'ps_claim'], actions: ['map'] },
  { id: 'mine', commands: ['mine', 'mine_time', 'mine_leave', 'minershop'], actions: [] },
  { id: 'market', commands: ['ah', 'sell', 'mail'], actions: ['market', 'player'] },
  { id: 'bank', commands: ['bank', 'bal'], actions: ['casino'] },
  { id: 'clans', commands: ['clan_create', 'clan_invite', 'clan_join', 'clan_sethome', 'clan_home', 'clan_bank', 'clan_info', 'clan_relation', 'clan_chat', 'clan_leave'], actions: ['clan'] },
  { id: 'pvp', commands: [], actions: [] },
  { id: 'raids', commands: ['raid'], actions: [] },
  { id: 'casino', commands: ['casino', 'bank'], actions: ['casino'] },
  { id: 'repair', commands: ['services'], actions: [] },
  { id: 'chat', commands: ['tell', 'r', 'clan_chat'], actions: ['chat'] },
  { id: 'website', commands: ['website_link', 'website_email'], actions: ['account', 'player', 'leaderboards'] },
  { id: 'settings', commands: ['menu', 'help', 'lang', 'sb', 'actionbar', 'report', 'report_reply'], actions: [] },
]

const STORAGE_KEY = 'oasis.onboarding.v1'

const DEFAULT_STATE: OnboardingState = {
  bannerDismissed: false,
  completedSteps: [],
}

function isStepId(value: unknown): value is GuideStepId {
  return typeof value === 'string' && (ALL_GUIDE_STEP_IDS as readonly string[]).includes(value)
}

function normalizeState(raw: unknown): OnboardingState {
  if (!raw || typeof raw !== 'object') return { bannerDismissed: false, completedSteps: [] }
  const obj = raw as Record<string, unknown>
  const bannerDismissed = Boolean(obj.bannerDismissed)
  const completedSteps: GuideStepId[] = []
  if (Array.isArray(obj.completedSteps)) {
    for (const item of obj.completedSteps) {
      if (isStepId(item) && !completedSteps.includes(item)) {
        completedSteps.push(item)
      }
    }
  }
  return { bannerDismissed, completedSteps }
}

export function readOnboardingState(storage?: Pick<Storage, 'getItem'> | null): OnboardingState {
  try {
    const store = storage ?? (typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null)
    if (!store) return { ...DEFAULT_STATE, completedSteps: [] }
    const raw = store.getItem(STORAGE_KEY)
    if (!raw) return { ...DEFAULT_STATE, completedSteps: [] }
    return normalizeState(JSON.parse(raw))
  } catch {
    return { ...DEFAULT_STATE, completedSteps: [] }
  }
}

export function writeOnboardingState(
  state: OnboardingState,
  storage?: Pick<Storage, 'setItem'> | null,
): void {
  try {
    const store = storage ?? (typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null)
    if (!store) return
    store.setItem(STORAGE_KEY, JSON.stringify(normalizeState(state)))
  } catch {
    // ignore unavailable storage
  }
}

export function toggleGuideStep(state: OnboardingState, stepId: GuideStepId): OnboardingState {
  const has = state.completedSteps.includes(stepId)
  return {
    ...state,
    completedSteps: has
      ? state.completedSteps.filter((id) => id !== stepId)
      : [...state.completedSteps, stepId],
  }
}

export function dismissOnboardingBanner(state: OnboardingState): OnboardingState {
  return {
    ...state,
    bannerDismissed: true,
  }
}

export function resetOnboardingState(): OnboardingState {
  return {
    bannerDismissed: false,
    completedSteps: [],
  }
}

export function effectiveCompletedSteps(
  state: OnboardingState,
  linkedCount: number,
): GuideStepId[] {
  const result = [...state.completedSteps]
  if (linkedCount > 0 && !result.includes('link')) {
    result.unshift('link')
  }
  return result
}

export function onboardingProgress(
  state: OnboardingState,
  linkedCount: number,
): { done: number; total: number; percent: number } {
  const done = effectiveCompletedSteps(state, linkedCount).length
  const total = ALL_GUIDE_STEP_IDS.length
  const percent = total > 0 ? Math.round((done / total) * 100) : 0
  return { done, total, percent }
}
