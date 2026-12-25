import { createContext } from 'react'

/** The status bar slot of the surrounding window; null outside a window or before it mounts. */
export const WindowStatusContext = createContext<HTMLElement | null>(null)
