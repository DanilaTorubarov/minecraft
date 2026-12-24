export type WindowRect = { x: number; y: number; width: number; height: number }
export type DesktopSize = { width: number; height: number }
export type WindowKind = 'account' | 'settings' | 'stats' | 'player' | 'casino' | 'marketplace' | 'admin' | 'chat' | 'map' | 'leaderboards' | 'clan' | 'reports' | 'news' | 'profile' | 'guide' | 'trout' | 'music'
export type ResizeDirection = 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw'

export function fitWindow(rect: WindowRect, area: DesktopSize, minWidth = 520): WindowRect {
  const width = Math.max(1, Math.min(area.width - 24, Math.max(minWidth, rect.width)))
  const height = Math.max(1, Math.min(area.height - 16, Math.max(240, rect.height)))
  return {
    width, height,
    x: Math.max(12, Math.min(rect.x, area.width - width - 12)),
    y: Math.max(8, Math.min(rect.y, area.height - height - 8)),
  }
}

export function resizeWindow(
  start: WindowRect,
  direction: ResizeDirection,
  dx: number,
  dy: number,
  area: DesktopSize,
  minWidth = 520,
  minHeight = 240,
): WindowRect {
  const effectiveMinWidth = Math.max(1, Math.min(area.width - 24, minWidth))
  const effectiveMinHeight = Math.max(1, Math.min(area.height - 16, minHeight))
  let left = start.x
  let right = start.x + start.width
  let top = start.y
  let bottom = start.y + start.height

  if (direction.includes('e')) {
    right = Math.min(area.width - 12, Math.max(left + effectiveMinWidth, right + dx))
  }
  if (direction.includes('w')) {
    left = Math.max(12, Math.min(right - effectiveMinWidth, left + dx))
  }
  if (direction.includes('s')) {
    bottom = Math.min(area.height - 8, Math.max(top + effectiveMinHeight, bottom + dy))
  }
  if (direction.includes('n')) {
    top = Math.max(8, Math.min(bottom - effectiveMinHeight, top + dy))
  }

  return fitWindow({ x: left, y: top, width: right - left, height: bottom - top }, area, minWidth)
}

export function initialWindow(area: DesktopSize, kind: WindowKind = 'account'): WindowRect {
  if (kind === 'settings') {
    const width = Math.min(780, area.width - 96)
    return fitWindow({
      width, height: Math.min(600, area.height - 40),
      x: area.width - width - 64,
      y: 62,
    }, area, 380)
  }
  if (kind === 'casino') {
    // Tall enough for a whole game, its controls and the demo bar without scrolling.
    const width = Math.min(980, area.width - 96)
    return fitWindow({
      width, height: Math.min(760, area.height - 24),
      x: (area.width - width) / 2 + 24,
      y: 12,
    }, area, 520)
  }
  if (kind === 'chat') {
    const width = Math.min(820, area.width - 96)
    return fitWindow({
      width, height: Math.min(620, area.height - 40),
      x: (area.width - width) / 2 + 30,
      y: 45,
    }, area, 480)
  }
  if (kind === 'map') {
    const width = Math.min(1080, area.width - 64)
    return fitWindow({
      width, height: Math.min(680, area.height - 30),
      x: (area.width - width) / 2,
      y: 28,
    }, area, 600)
  }
  if (kind === 'leaderboards') {
    const width = Math.min(1080, area.width - 64)
    return fitWindow({
      width, height: Math.min(690, area.height - 36),
      x: (area.width - width) / 2,
      y: 32,
    }, area, 520)
  }
  if (kind === 'reports') {
    const width = Math.min(940, area.width - 96)
    return fitWindow({
      width, height: Math.min(660, area.height - 36),
      x: (area.width - width) / 2 + 18,
      y: 30,
    }, area, 520)
  }
  if (kind === 'news') {
    const width = Math.min(820, area.width - 80)
    return fitWindow({
      width, height: Math.min(660, area.height - 32),
      x: (area.width - width) / 2 - 14,
      y: 26,
    }, area, 500)
  }
  if (kind === 'profile') {
    const width = Math.min(860, area.width - 72)
    return fitWindow({
      width, height: Math.min(680, area.height - 36),
      x: (area.width - width) / 2,
      y: 30,
    }, area, 520)
  }
  if (kind === 'guide') {
    const width = Math.min(820, area.width - 80)
    return fitWindow({
      width, height: Math.min(620, area.height - 36),
      x: (area.width - width) / 2 - 12,
      y: 28,
    }, area, 520)
  }
  if (kind === 'trout') {
    const width = Math.min(480, area.width - 48)
    return fitWindow({
      width, height: Math.min(600, area.height - 32),
      x: (area.width - width) / 2,
      y: 24,
    }, area, 380)
  }
  if (kind === 'music') {
    const width = Math.min(400, Math.max(320, area.width - 36))
    const height = Math.min(470, area.height - 40)
    return fitWindow({
      width,
      height,
      x: area.width - width - 18,
      y: area.height - height - 12,
    }, area, 360)
  }
  if (kind === 'admin') {
    // Wide enough for the section list to stay beside the content.
    const width = Math.min(1180, area.width - 64)
    return fitWindow({
      width, height: Math.min(720, area.height - 24),
      x: (area.width - width) / 2,
      y: 12,
    }, area, 520)
  }
  if (kind === 'stats' || kind === 'player' || kind === 'marketplace' || kind === 'clan') {
    const width = Math.min(960, area.width - 96)
    return fitWindow({
      width, height: Math.min(640, area.height - 40),
      x: (area.width - width) / 2,
      y: 42,
    }, area, 520)
  }
  const width = Math.min(1040, area.width - 96)
  return fitWindow({
    width, height: Math.min(680, area.height - 40),
    x: (area.width - width) / 2,
    y: 20,
  }, area, 520)
}
