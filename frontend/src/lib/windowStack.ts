export type DesktopWindowId =
  | 'account'
  | 'settings'
  | 'market'
  | 'stats'
  | 'casino'
  | 'admin'
  | 'chat'
  | 'map'
  | 'clan'
  | 'leaderboards'
  | 'reports'
  | 'news'
  | 'player'
  | 'profile'
  | 'guide'
  | 'trout'
  | 'music'

/**
 * Open a window (or bring an already-open window to the front of the stack).
 */
export function openWindowInStack(
  stack: readonly DesktopWindowId[],
  id: DesktopWindowId,
): DesktopWindowId[] {
  return [...stack.filter((item) => item !== id), id]
}

/**
 * Focus a window only if it is already open; never opens a closed window.
 */
export function focusWindowInStack(
  stack: readonly DesktopWindowId[],
  id: DesktopWindowId,
): DesktopWindowId[] {
  if (!stack.includes(id)) return [...stack]
  if (stack[stack.length - 1] === id) return [...stack]
  return [...stack.filter((item) => item !== id), id]
}

/**
 * Close a single window without forcibly reopening any other window.
 */
export function closeWindowInStack(
  stack: readonly DesktopWindowId[],
  id: DesktopWindowId,
): DesktopWindowId[] {
  return stack.filter((item) => item !== id)
}

/**
 * Close all open desktop windows at once.
 */
export function closeAllWindows(): DesktopWindowId[] {
  return []
}

/**
 * Return the topmost active window, or null when all windows are closed.
 */
export function activeWindowInStack(
  stack: readonly DesktopWindowId[],
): DesktopWindowId | null {
  return stack.length > 0 ? stack[stack.length - 1] : null
}

/**
 * Check whether a given window is currently open.
 */
export function isWindowOpen(
  stack: readonly DesktopWindowId[],
  id: DesktopWindowId,
): boolean {
  return stack.includes(id)
}
