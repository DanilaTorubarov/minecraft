export type ServerDataScope = 'links' | 'stats'

type Listener = (scope: ServerDataScope) => void

const listeners = new Set<Listener>()

/**
 * Tell mounted views that server-owned data changed. Mutations call this after
 * the server accepts them; subscribers then re-read the authoritative state.
 */
export function invalidateServerData(...scopes: ServerDataScope[]): void {
  for (const scope of scopes) {
    for (const listener of listeners) {
      listener(scope)
    }
  }
}

/** Subscribe to one server-data scope. The returned cleanup is React-friendly. */
export function onServerDataInvalidated(
  scope: ServerDataScope,
  listener: () => void,
): () => void {
  const scopedListener: Listener = (changedScope) => {
    if (changedScope === scope) {
      listener()
    }
  }
  listeners.add(scopedListener)
  return () => listeners.delete(scopedListener)
}

let roundsPlaying = 0

/** A game is still showing a round whose result the server already knows. */
export function resultsHeld(): boolean {
  return roundsPlaying > 0
}

/**
 * Keeps every balance on screen as it was until the round has been shown to its end.
 * Call before the stake is sent; the returned function, safe to call twice, lets the
 * windows read the new balance.
 */
export function holdResults(): () => void {
  let held = true
  roundsPlaying += 1
  return () => {
    if (!held) return
    held = false
    roundsPlaying -= 1
    if (roundsPlaying === 0) invalidateServerData('stats')
  }
}
