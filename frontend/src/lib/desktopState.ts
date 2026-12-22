import type { WindowKind, WindowRect } from './windowGeometry.ts'
import type { DesktopWindowId } from './windowStack.ts'

export const DESKTOP_STATE_STORAGE_KEY = 'oasis-desktop-state-v1'

export type SavedWindowLayout = {
  rect: WindowRect
  maximized: boolean
}

export type DesktopState = {
  openWindows?: DesktopWindowId[]
  windows: Partial<Record<WindowKind, SavedWindowLayout>>
}

const VALID_WINDOW_IDS: ReadonlySet<DesktopWindowId> = new Set([
  'account',
  'settings',
  'market',
  'stats',
  'casino',
  'admin',
  'chat',
  'map',
  'clan',
  'leaderboards',
  'reports',
  'news',
  'player',
  'profile',
  'guide',
  'trout',
  'music',
])

const VALID_WINDOW_KINDS: ReadonlySet<WindowKind> = new Set([
  'account',
  'settings',
  'marketplace',
  'stats',
  'casino',
  'admin',
  'chat',
  'map',
  'clan',
  'leaderboards',
  'reports',
  'news',
  'player',
  'profile',
  'guide',
  'trout',
  'music',
])

type StorageLike = Pick<Storage, 'getItem' | 'setItem'>

function defaultStorage(): StorageLike | null {
  try {
    return typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null
  } catch {
    return null
  }
}

function isValidRect(value: unknown): value is WindowRect {
  if (!value || typeof value !== 'object') return false
  const candidate = value as Record<string, unknown>
  return (
    typeof candidate.x === 'number' && Number.isFinite(candidate.x)
    && typeof candidate.y === 'number' && Number.isFinite(candidate.y)
    && typeof candidate.width === 'number' && Number.isFinite(candidate.width) && candidate.width > 0
    && typeof candidate.height === 'number' && Number.isFinite(candidate.height) && candidate.height > 0
  )
}

function sanitizeOpenWindows(value: unknown): DesktopWindowId[] | undefined {
  if (!Array.isArray(value)) return undefined
  const seen = new Set<DesktopWindowId>()
  const out: DesktopWindowId[] = []
  for (const item of value) {
    if (typeof item === 'string' && VALID_WINDOW_IDS.has(item as DesktopWindowId)) {
      const id = item as DesktopWindowId
      if (!seen.has(id)) {
        seen.add(id)
        out.push(id)
      }
    }
  }
  return out
}

export function readDesktopState(storage: StorageLike | null = defaultStorage()): DesktopState {
  if (!storage) return { windows: {} }
  try {
    const raw = storage.getItem(DESKTOP_STATE_STORAGE_KEY)
    if (!raw) return { windows: {} }
    const parsed = JSON.parse(raw) as Record<string, unknown> | null
    if (!parsed || typeof parsed !== 'object') return { windows: {} }

    const openWindows = sanitizeOpenWindows(parsed.openWindows)
    const windows: Partial<Record<WindowKind, SavedWindowLayout>> = {}
    if (parsed.windows && typeof parsed.windows === 'object') {
      const rawWindows = parsed.windows as Record<string, unknown>
      for (const kind of VALID_WINDOW_KINDS) {
        const entry = rawWindows[kind]
        if (!entry || typeof entry !== 'object') continue
        const layout = entry as Record<string, unknown>
        if (isValidRect(layout.rect) && typeof layout.maximized === 'boolean') {
          windows[kind] = {
            rect: {
              x: layout.rect.x,
              y: layout.rect.y,
              width: layout.rect.width,
              height: layout.rect.height,
            },
            maximized: layout.maximized,
          }
        }
      }
    }
    return openWindows !== undefined ? { openWindows, windows } : { windows }
  } catch {
    return { windows: {} }
  }
}

function writeDesktopState(state: DesktopState, storage: StorageLike | null = defaultStorage()): void {
  if (!storage) return
  try {
    storage.setItem(DESKTOP_STATE_STORAGE_KEY, JSON.stringify(state))
  } catch {
    // Ignore quota or private-browsing storage errors.
  }
}

export function readOpenWindows(
  fallback: DesktopWindowId[],
  storage: StorageLike | null = defaultStorage(),
): DesktopWindowId[] {
  const state = readDesktopState(storage)
  return state.openWindows !== undefined ? state.openWindows : [...fallback]
}

export function writeOpenWindows(
  openWindows: readonly DesktopWindowId[],
  storage: StorageLike | null = defaultStorage(),
): void {
  const state = readDesktopState(storage)
  const sanitized = sanitizeOpenWindows(openWindows) ?? []
  writeDesktopState({ ...state, openWindows: sanitized }, storage)
}

export function readWindowLayout(
  kind: WindowKind,
  storage: StorageLike | null = defaultStorage(),
): SavedWindowLayout | null {
  const state = readDesktopState(storage)
  return state.windows[kind] ?? null
}

export function writeWindowLayout(
  kind: WindowKind,
  layout: SavedWindowLayout,
  storage: StorageLike | null = defaultStorage(),
): void {
  if (!isValidRect(layout.rect) || typeof layout.maximized !== 'boolean') return
  const state = readDesktopState(storage)
  writeDesktopState({
    ...state,
    windows: {
      ...state.windows,
      [kind]: {
        rect: {
          x: layout.rect.x,
          y: layout.rect.y,
          width: layout.rect.width,
          height: layout.rect.height,
        },
        maximized: layout.maximized,
      },
    },
  }, storage)
}

export function clearWindowLayout(
  kind: WindowKind,
  storage: StorageLike | null = defaultStorage(),
): void {
  const state = readDesktopState(storage)
  if (!(kind in state.windows)) return
  const nextWindows = { ...state.windows }
  delete nextWindows[kind]
  writeDesktopState({ ...state, windows: nextWindows }, storage)
}
