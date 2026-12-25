/**
 * Live updates. The server says *that* a topic changed; the window then asks its ordinary
 * endpoint. While the connection is up, windows poll only as a slow safety net; without it
 * they poll at their own pace, exactly as before it existed.
 */
export type LiveTopic =
  | 'chat' | 'conversations' | 'mail' | 'market' | 'inventory' | 'privates' | 'stats'
  | 'skin' | 'clans' | 'links' | 'reports' | 'notifications' | 'news' | 'maintenance'

/** How often a window still asks by itself while signals arrive. */
export const SAFETY_POLL_MS = 30_000
/** Everyone hears a public signal at once; the answers are asked for a moment apart. */
const SPREAD_MS = 250
/** After a refusal, which EventSource does not retry by itself. */
const REOPEN_MS = 60_000

type Listener = { topics: ReadonlySet<LiveTopic>; changed: () => void; reschedule: () => void }

const listeners = new Set<Listener>()
let source: EventSource | null = null
let reopenTimer: ReturnType<typeof setTimeout> | undefined
let wanted = false
let connected = false

function setConnected(next: boolean): void {
  if (connected === next) return
  connected = next
  listeners.forEach((listener) => listener.reschedule())
}

function announce(topics: string[]): void {
  const all = topics.includes('all')
  for (const listener of [...listeners]) {
    if (all || topics.some((topic) => listener.topics.has(topic as LiveTopic))) listener.changed()
  }
}

function close(): void {
  clearTimeout(reopenTimer)
  source?.close()
  source = null
  setConnected(false)
}

function open(): void {
  if (!wanted || source !== null || document.visibilityState !== 'visible' || typeof EventSource === 'undefined') return
  const opened = new EventSource('/api/live')
  source = opened
  opened.addEventListener('ready', () => {
    if (source !== opened) return
    setConnected(true)
    // Whatever changed while nobody was listening.
    announce(['all'])
  })
  opened.onmessage = (event: MessageEvent<string>) => {
    if (source === opened) announce(event.data.split(' '))
  }
  opened.onerror = () => {
    if (source !== opened) return
    setConnected(false)
    if (opened.readyState === EventSource.CLOSED) {
      source = null
      clearTimeout(reopenTimer)
      reopenTimer = setTimeout(open, REOPEN_MS)
    }
  }
}

/** Keeps one connection for the whole page, only while someone is looking at it. */
export function startLive(): () => void {
  wanted = true
  const onVisibility = () => {
    if (document.visibilityState === 'visible') open()
    else close()
  }
  document.addEventListener('visibilitychange', onVisibility)
  open()
  return () => {
    wanted = false
    document.removeEventListener('visibilitychange', onVisibility)
    close()
  }
}

/**
 * Calls `load` when one of the topics changed, and on a timer. `everyMs` is both the pace
 * without a connection and the shortest gap between two calls, so signals can never cause
 * more requests than plain polling did. The first load stays with the caller.
 */
export function pollLive(topics: readonly LiveTopic[], load: () => unknown, everyMs: number): () => void {
  let last = Date.now()
  let timer: ReturnType<typeof setTimeout> | undefined
  let due = Infinity

  const run = () => {
    due = Infinity
    if (document.visibilityState === 'visible') {
      last = Date.now()
      void load()
      schedule(last + (connected ? Math.max(everyMs, SAFETY_POLL_MS) : everyMs))
    } else {
      // Asked again once the page is looked at; until then nothing needs it.
      schedule(Date.now() + everyMs)
    }
  }
  const schedule = (at: number) => {
    clearTimeout(timer)
    due = at
    timer = setTimeout(run, Math.max(0, at - Date.now()))
  }
  const listener: Listener = {
    topics: new Set(topics),
    changed: () => {
      const now = Date.now()
      const at = Math.max(now + Math.random() * SPREAD_MS, last + everyMs)
      if (at < due) schedule(at)
    },
    reschedule: () => {
      if (!connected) schedule(Math.min(due, Math.max(Date.now(), last + everyMs)))
    },
  }
  listeners.add(listener)
  schedule(last + (connected ? Math.max(everyMs, SAFETY_POLL_MS) : everyMs))
  return () => {
    listeners.delete(listener)
    clearTimeout(timer)
  }
}
