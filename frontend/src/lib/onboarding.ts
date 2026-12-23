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
  summary: string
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
  { id: 'help', command: '/help [topic]', category: 'basics', summary: 'Open the interactive in-game guide (basics, travel, spawn, privates, economy, clans, chat)' },
  { id: 'website_link', command: '/website link <code>', category: 'basics', summary: 'Link your Minecraft character to your web panel account (up to 3 accounts)' },
  { id: 'website_email', command: '/website email', category: 'basics', summary: 'Privately remind you which website email is linked to your character' },
  { id: 'lang', command: '/lang [ru|en]', category: 'basics', summary: 'Switch your personal server language and spawn holograms (RU/EN)' },
  { id: 'quests', command: '/quests', category: 'basics', summary: 'Open starter chapters & daily contract quests GUI for coin rewards' },
  { id: 'services', command: '/services repair [confirm]', category: 'basics', summary: 'Repair iron, gold, diamond, or netherite equipment (up to 3/day)' },
  { id: 'report', command: '/report bug|player|other <text>', category: 'basics', summary: 'Submit a bug or player report synced across Web, Discord, and Telegram' },
  { id: 'report_reply', command: '/report reply <text>', category: 'basics', summary: 'Reply to your latest report thread directly from Minecraft' },

  // Travel & Teleports
  { id: 'spawn', command: '/spawn', category: 'travel', summary: 'Teleport to the server spawn (5s warmup, 1m cooldown, blocked in PvP)' },
  { id: 'bed', command: '/bed', category: 'travel', summary: 'Teleport to your bed or respawn anchor (5s warmup, 1m cooldown, blocked in PvP)' },
  { id: 'rtp', command: '/rtp', category: 'travel', summary: 'Random teleport inside the map (200-950 blocks, 1h shared cooldown, 5s warmup)' },
  { id: 'rtp_far', command: '/rtp far', category: 'travel', summary: 'Random teleport beyond the map (1100-4800 blocks, 1h shared cooldown, 5s warmup)' },

  // Spawn, PvP & Casino
  { id: 'casino', command: '/casino [roulette|mines]', category: 'spawn', summary: 'Open Lucky Chest or Minesweeper inside the spawn casino zone' },

  // Privates, Mine & Raids
  { id: 'ps_buy', command: '/ps buy', category: 'privates', summary: 'Buy a Protection Core (1st: 400, 2nd: 12,000, 3rd: 30,000 coins)' },
  { id: 'ps_gui', command: '/ps gui', category: 'privates', summary: 'Open the Protection Core panel, manage members & fuel' },
  { id: 'ps_border', command: '/ps border [1-3]', category: 'privates', summary: 'Highlight your private zone boundary with particles' },
  { id: 'home', command: '/home [1|2|3]', category: 'privates', summary: 'Fast-travel teleport to one of your placed, fueled Protection Cores' },
  { id: 'mine', command: '/mine [enter|time|leave|shop]', category: 'privates', summary: 'Enter the 5-minute Mining Dimension expedition (4h cooldown)' },
  { id: 'minershop', command: '/minershop', category: 'privates', summary: 'Buy Prospector Pickaxes (200 / 1,800 / 9,500 / 24,000 coins)' },
  { id: 'raid', command: '/raid', category: 'privates', summary: 'Buy Breach Charge (10,000) & Raid TNT (4,000) and view siege rules' },

  // Economy, Market & Mail
  { id: 'bal', command: '/bal', category: 'economy', summary: 'Display your current pocket and server coin balance' },
  { id: 'bank', command: '/bank', category: 'economy', summary: 'Open the Web Bank GUI to deposit or withdraw coins safely' },
  { id: 'ah', command: '/ah', category: 'economy', summary: 'Browse and buy player listings in the Marketplace (/market)' },
  { id: 'sell', command: '/sell <price> [stack]', category: 'economy', summary: 'List the item or stack in your main hand on the Marketplace' },
  { id: 'mail', command: '/mail', category: 'economy', summary: 'Inspect and claim offline mail & web parcel deliveries' },

  // Clans
  { id: 'clan_create', command: '/clan create <tag> <name>', category: 'clans', summary: 'Create a new clan with a shared tag, diplomacy & treasury' },
  { id: 'clan_invite', command: '/clan invite <player>', category: 'clans', summary: 'Invite an online player into your clan' },
  { id: 'clan_home', command: '/clan home', category: 'clans', summary: 'Teleport to your clan headquarters (set with /clan sethome)' },
  { id: 'clan_bank', command: '/clan bank', category: 'clans', summary: 'Open or deposit coins into your clan treasury' },
  { id: 'clan_info', command: '/clan info', category: 'clans', summary: 'Inspect clan roster, allies, enemies & territory status' },

  // Chat & HUD
  { id: 'tell', command: '/tell <player> <msg>', category: 'chat', summary: 'Send a direct message delivered in-game and to website Chat DMs' },
  { id: 'r', command: '/r <msg>', category: 'chat', summary: 'Reply to the last player or web user who sent you a DM' },
  { id: 'sb', command: '/sb [on|off]', category: 'chat', summary: 'Toggle the compact Oasis Aero HUD sidebar (/scoreboard)' },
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
