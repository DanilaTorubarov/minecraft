/** What players type into Minecraft to join. The Java port is the default one. */
export const SERVER_ADDRESS = 'oasisaero.ru'
export const BEDROCK_PORT = 19132

export type SocialId = 'discord' | 'channel' | 'chat'

export const SOCIAL_LINKS: readonly { id: SocialId; url: string }[] = [
  { id: 'discord', url: 'https://discord.gg/dvA4ng65FP' },
  { id: 'channel', url: 'https://t.me/oasisaero' },
  { id: 'chat', url: 'https://t.me/oasisaerochat' },
]
