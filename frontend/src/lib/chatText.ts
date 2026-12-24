// Pure helpers for messages bridged from Discord and Telegram (no assets, so
// `node --test` can load them).

/** Bridged senders arrive as "[Discord] name"; the badge already says where from. */
export function bridgedSenderName(name: string): string {
  return name.replace(/^\[(?:Discord|TG|Telegram)\]\s*/i, '').trim() || name
}

/** Discord sends mentions and custom emoji as raw ids nobody can read. */
export function readableChatText(text: string, mention: string): string {
  return text
    .replace(/<@[!&]?\d+>/g, `@${mention}`)
    .replace(/<#\d+>/g, '#')
    .replace(/<a?:(\w+):\d+>/g, ':$1:')
}

/** Up to two letters for a sender without a Minecraft head. */
export function nameInitials(name: string): string {
  const words = bridgedSenderName(name).split(/\s+/).map((part) => part.replace(/^[^\p{L}\p{N}]+/u, '')).filter(Boolean)
  return words.slice(0, 2).map((part) => [...part][0]).join('').toUpperCase() || '?'
}
