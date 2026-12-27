/** Resolve player head thumbnail URL via our own backend proxy (keeps client IPs off third-party hosts),
 * falling back to bundled official Steve head when missing or unloaded. */
export function playerHeadSrc(
  textureHash: string | null | undefined,
  failedHash: string | null | undefined,
  fallbackSrc: string,
): string {
  const trimmed = textureHash?.trim()
  if (!trimmed || failedHash === trimmed) {
    return fallbackSrc
  }
  return `/api/skins/head/${encodeURIComponent(trimmed)}`
}

/** Resolve full skin texture URL via our own backend proxy, falling back to bundled official Steve skin. */
export function playerSkinSrc(
  textureHash: string | null | undefined,
  fallbackSrc: string,
): string {
  const trimmed = textureHash?.trim()
  if (!trimmed) {
    return fallbackSrc
  }
  return `/api/skins/texture/${encodeURIComponent(trimmed)}`
}
