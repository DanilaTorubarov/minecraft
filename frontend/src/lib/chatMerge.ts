/** How far behind its newest message a thread asks again. Message ids are handed out
 *  before a message is saved, so a slower one can appear after a higher id. */
export const CHAT_POLL_OVERLAP = 20

/** Adds fetched messages to a thread: each id once, in id order. Returns `prev` itself
 *  when nothing is new, so React skips the render. */
export function mergeMessages<T extends { id: number }>(prev: T[], incoming: T[]): T[] {
  const known = new Set(prev.map((message) => message.id))
  const added = incoming.filter((message) => !known.has(message.id))
  if (added.length === 0) return prev
  return [...prev, ...added].sort((a, b) => a.id - b.id)
}
