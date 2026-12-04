/** Resolve player head thumbnail URL, falling back to bundled official Steve head when missing or unloaded. */
export function playerHeadSrc(
  textureHash: string | null | undefined,
  failedHash: string | null | undefined,
  fallbackSrc: string,
): string {
  const trimmed = textureHash?.trim()
  if (!trimmed || failedHash === trimmed) {
    return fallbackSrc
  }
  return `https://mc-heads.net/avatar/${trimmed}/64`
}

/** Resolve full skin texture URL, falling back to bundled official Steve skin when none is reported yet. */
export function playerSkinSrc(
  textureHash: string | null | undefined,
  fallbackSrc: string,
): string {
  const trimmed = textureHash?.trim()
  if (!trimmed) {
    return fallbackSrc
  }
  return `https://textures.minecraft.net/texture/${trimmed}`
}
