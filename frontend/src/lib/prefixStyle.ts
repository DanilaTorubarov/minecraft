export const PREFIX_ANIMATIONS = ['none', 'flow', 'pulse', 'rainbow'] as const
export type PrefixAnimation = (typeof PREFIX_ANIMATIONS)[number]

export interface PrefixLook {
  color: string
  color_to: string | null
  animation: PrefixAnimation
}

/** Matches the plugin's PlayerPrefixInfo: an animation without a second colour shines white. */
export function prefixColors(look: PrefixLook): { from: string; to: string } {
  return { from: look.color, to: look.color_to ?? (look.animation === 'none' ? look.color : '#ffffff') }
}
