import { useSyncExternalStore } from 'react'

export const WALLPAPER_KEY = 'minecraft-wallpaper'

export type WallpaperPresetId =
  | 'asadal-stock-18'
  | 'night-park'
  | 'asadal-stock-2'
  | 'asadal-stock-15'
  | 'perfect-hue-1'
  | 'perfect-hue-3'

export type WallpaperPreference = 'auto' | WallpaperPresetId

export type WallpaperPreset = {
  id: WallpaperPresetId
  labelKey: string
  isNight: boolean
  sceneOffset: boolean
}

export const WALLPAPER_PRESETS: readonly WallpaperPreset[] = [
  {
    id: 'asadal-stock-18',
    labelKey: 'settings.wallpaper.asadal18',
    isNight: false,
    sceneOffset: true,
  },
  {
    id: 'night-park',
    labelKey: 'settings.wallpaper.nightPark',
    isNight: true,
    sceneOffset: false,
  },
  {
    id: 'asadal-stock-2',
    labelKey: 'settings.wallpaper.asadal2',
    isNight: false,
    sceneOffset: false,
  },
  {
    id: 'asadal-stock-15',
    labelKey: 'settings.wallpaper.asadal15',
    isNight: false,
    sceneOffset: false,
  },
  {
    id: 'perfect-hue-1',
    labelKey: 'settings.wallpaper.perfectHue1',
    isNight: false,
    sceneOffset: false,
  },
  {
    id: 'perfect-hue-3',
    labelKey: 'settings.wallpaper.perfectHue3',
    isNight: true,
    sceneOffset: false,
  },
] as const

const PRESET_MAP = new Map<WallpaperPresetId, WallpaperPreset>(
  WALLPAPER_PRESETS.map((preset) => [preset.id, preset]),
)

export function parseWallpaper(value: string | null): WallpaperPreference {
  if (value === 'auto' || value === null) return 'auto'
  return PRESET_MAP.has(value as WallpaperPresetId) ? (value as WallpaperPresetId) : 'auto'
}

export function readWallpaper(): WallpaperPreference {
  try {
    return parseWallpaper(localStorage.getItem(WALLPAPER_KEY))
  } catch {
    return 'auto'
  }
}

export function resolveWallpaper(
  preference: WallpaperPreference,
  isDarkTheme: boolean,
): WallpaperPreset {
  if (preference !== 'auto') {
    const found = PRESET_MAP.get(preference)
    if (found) return found
  }
  const fallbackId: WallpaperPresetId = isDarkTheme ? 'night-park' : 'asadal-stock-18'
  return PRESET_MAP.get(fallbackId) ?? WALLPAPER_PRESETS[0]
}

let currentPreference: WallpaperPreference = readWallpaper()
const subscribers = new Set<() => void>()

function notify() {
  subscribers.forEach((listener) => listener())
}

export function getWallpaperPreference(): WallpaperPreference {
  return currentPreference
}

export function writeWallpaper(preference: WallpaperPreference) {
  const next = parseWallpaper(preference)
  currentPreference = next
  try {
    localStorage.setItem(WALLPAPER_KEY, next)
  } catch {
    // Still works for this visit without storage.
  }
  notify()
}

export function subscribeWallpaper(listener: () => void): () => void {
  subscribers.add(listener)
  return () => {
    subscribers.delete(listener)
  }
}

if (typeof window !== 'undefined') {
  window.addEventListener('storage', (event) => {
    if (event.key === WALLPAPER_KEY || event.key === null) {
      currentPreference = parseWallpaper(event.newValue)
      notify()
    }
  })
}

export function useWallpaperSetting(): [WallpaperPreference, (next: WallpaperPreference) => void] {
  const preference = useSyncExternalStore<WallpaperPreference>(
    subscribeWallpaper,
    getWallpaperPreference,
    (): WallpaperPreference => 'auto',
  )
  return [preference, writeWallpaper]
}
