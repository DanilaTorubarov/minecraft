export type GuideStepId = 'link' | 'private' | 'market' | 'social' | 'games'

export type GuideCommandCategory =
  | 'basics'
  | 'travel'
  | 'spawn'
  | 'privates'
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
  'private',
  'market',
  'social',
  'games',
] as const

export const GUIDE_COMMANDS: readonly GuideCommandEntry[] = [
  // Basics
  { id: 'help', command: '/help [topic]', category: 'basics' },
  { id: 'website_link', command: '/website link <code>', category: 'basics' },
  { id: 'website_email', command: '/website email', category: 'basics' },
  { id: 'lang', command: '/lang [ru|en]', category: 'basics' },
  { id: 'quests', command: '/quests', category: 'basics' },
  { id: 'services', command: '/services repair [confirm]', category: 'basics' },
  { id: 'report', command: '/report bug|player|other <text>', category: 'basics' },
  { id: 'report_reply', command: '/report reply <text>', category: 'basics' },

  // Travel & Teleports
  { id: 'spawn', command: '/spawn', category: 'travel' },
  { id: 'bed', command: '/bed', category: 'travel' },
  { id: 'rtp', command: '/rtp', category: 'travel' },
  { id: 'rtp_far', command: '/rtp far', category: 'travel' },

  // Spawn, PvP & Casino
  { id: 'casino', command: '/casino [roulette|mines]', category: 'spawn' },

  // Privates, Mine & Raids
  { id: 'ps_buy', command: '/ps buy', category: 'privates' },
  { id: 'ps_gui', command: '/ps gui', category: 'privates' },
  { id: 'ps_border', command: '/ps border [1-3]', category: 'privates' },
  { id: 'home', command: '/home [1|2|3]', category: 'privates' },
  { id: 'mine', command: '/mine [enter|time|leave|shop]', category: 'privates' },
  { id: 'minershop', command: '/minershop', category: 'privates' },
  { id: 'raid', command: '/raid', category: 'privates' },

  // Economy, Market & Mail
  { id: 'bal', command: '/bal', category: 'economy' },
  { id: 'bank', command: '/bank', category: 'economy' },
  { id: 'ah', command: '/ah', category: 'economy' },
  { id: 'sell', command: '/sell <price> [stack]', category: 'economy' },
  { id: 'mail', command: '/mail', category: 'economy' },

  // Clans
  { id: 'clan_create', command: '/clan create <tag> <name>', category: 'clans' },
  { id: 'clan_invite', command: '/clan invite <player>', category: 'clans' },
  { id: 'clan_home', command: '/clan home', category: 'clans' },
  { id: 'clan_bank', command: '/clan bank', category: 'clans' },
  { id: 'clan_info', command: '/clan info', category: 'clans' },

  // Chat & HUD
  { id: 'tell', command: '/tell <player> <msg>', category: 'chat' },
  { id: 'r', command: '/r <msg>', category: 'chat' },
  { id: 'sb', command: '/sb [on|off]', category: 'chat' },
] as const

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
