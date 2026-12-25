import { useSyncExternalStore } from 'react'
import { getGameRules } from './api'
import type { GameRules } from './rules'

const MAX_AGE_MS = 5 * 60_000
const RETRY_MS = 10_000

let rules: GameRules | null = null
let loadedAt = 0
let loading = false
const listeners = new Set<() => void>()

/** One request for every window. The last rules stay on screen while they are asked again. */
export async function refreshGameRules(): Promise<void> {
  if (loading) return
  loading = true
  try {
    rules = await getGameRules()
    loadedAt = Date.now()
    listeners.forEach((listener) => listener())
  } catch {
    if (listeners.size > 0) window.setTimeout(() => { void refreshGameRules() }, RETRY_MS)
  } finally {
    loading = false
  }
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  if (Date.now() - loadedAt > MAX_AGE_MS) void refreshGameRules()
  return () => { listeners.delete(listener) }
}

/** The server's prices and rules, or null until they arrive. */
export function useGameRules(): GameRules | null {
  return useSyncExternalStore(subscribe, () => rules)
}
