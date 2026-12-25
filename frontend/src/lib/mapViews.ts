export type MapViewMode = '2d' | '3d'
export type MapCamera = 'perspective' | 'free'

export interface MapFocusTarget {
  world?: string | null
  x: number
  y?: number | null
  z: number
  label?: string
  activation: number
}

// BlueMap addresses are map:x:y:z:distance:rotation:angle:tilt:ortho:controls.
// A 2D map is the same terrain on an orthographic, top-down camera (ortho 1, angle and tilt 0);
// a 3D map keeps the perspective camera (ortho 0).
// The query makes browsers drop a map page they saved with the old security policy.
const MAP_PAGE = '/map/?v=2'

const MAP_URLS: Record<MapViewMode, Record<MapCamera, string>> = {
  '2d': {
    perspective: `${MAP_PAGE}#world:0:70:0:1200:0:0:0:1:flat`,
    free: `${MAP_PAGE}#world:0:70:0:1200:0:0:0:1:flat`,
  },
  '3d': {
    perspective: `${MAP_PAGE}#world:0:70:0:450:0:0.45:0:0:perspective`,
    free: `${MAP_PAGE}#world:0:40:0:300:0:0:0:0:free`,
  },
}

export function mapUrl(view: MapViewMode, camera: MapCamera): string {
  return MAP_URLS[view][camera]
}

/** Normalize a Minecraft world name into a safe BlueMap map ID (defaults to 'world'). */
export function normalizeBlueMapId(world?: string | null): string {
  const trimmed = (world ?? '').trim()
  if (!trimmed || !/^[a-zA-Z0-9_-]+$/.test(trimmed)) {
    return 'world'
  }
  return trimmed
}

/** Build a BlueMap hash URL focused directly on specific world coordinates. */
export function mapTargetUrl(
  target: Pick<MapFocusTarget, 'world' | 'x' | 'y' | 'z'>,
  view: MapViewMode = '3d',
  camera: MapCamera = 'perspective',
): string {
  const mapId = normalizeBlueMapId(target.world)
  const rx = Math.round(target.x)
  const ry = Math.round(target.y ?? 70)
  const rz = Math.round(target.z)
  if (view === '2d') {
    return `${MAP_PAGE}#${mapId}:${rx}:${ry}:${rz}:360:0:0:0:1:flat`
  }
  const angle = camera === 'free' ? 0 : 0.45
  const controls = camera === 'free' ? 'free' : 'perspective'
  return `${MAP_PAGE}#${mapId}:${rx}:${ry}:${rz}:220:0:${angle}:0:0:${controls}`
}

/** Format integer world coordinates suitable for chat, /tp, or notes. */
export function formatCoordinates(x: number, y: number, z: number): string {
  return `${Math.round(x)} ${Math.round(y)} ${Math.round(z)}`
}

/** Camera state that centers the current view on world spawn (0, 0). */
export function spawnView(view: MapViewMode): { distance: number; angle: number; tilt: number; ortho: number } {
  if (view === '2d') return { distance: 1200, angle: 0, tilt: 0, ortho: 1 }
  return { distance: 450, angle: 0.45, tilt: 0, ortho: 0 }
}
