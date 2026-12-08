import { useState, useRef, useEffect } from 'react'
import { useI18n } from '../lib/useI18n'
import {
  formatCoordinates,
  mapTargetUrl,
  mapUrl,
  spawnView,
  type MapCamera as CameraMode,
  type MapFocusTarget,
  type MapViewMode as ViewMode,
} from '../lib/mapViews'

interface BlueMapBridge {
  setPerspectiveView?: (animationDuration: number) => void
  setFreeFlight?: (animationDuration: number, startDistance?: number) => void
  setFlatView?: (animationDuration: number) => void
  resetCamera?: () => void
  loadPageAddress?: () => void
  updatePageAddress?: () => void
  mapViewer?: {
    map?: unknown
    controlsManager?: {
      position?: { set: (x: number, y: number, z: number) => void }
      distance?: number
      rotation?: number
      angle?: number
      tilt?: number
      ortho?: number
    }
    clearTileCache?: () => void
    updateLoadedMapArea?: () => void
  }
}

type BlueMapWindow = Window & {
  bluemap?: BlueMapBridge
}

type Props = {
  visible: boolean
  focusTarget?: MapFocusTarget | null
}

export default function MapPage({ visible, focusTarget = null }: Props) {
  const { t } = useI18n()
  const [iframeKey, setIframeKey] = useState(0)
  const [src, setSrc] = useState(mapUrl('3d', 'perspective'))
  const [loading, setLoading] = useState(true)
  const [view, setView] = useState<ViewMode>('3d')
  const [camera, setCamera] = useState<CameraMode>('perspective')
  const [copiedTarget, setCopiedTarget] = useState(false)
  const iframeRef = useRef<HTMLIFrameElement>(null)
  const [seenFocusActivation, setSeenFocusActivation] = useState(focusTarget?.activation ?? 0)
  if (focusTarget && focusTarget.activation !== seenFocusActivation) {
    setSeenFocusActivation(focusTarget.activation)
    setLoading(true)
    setSrc(mapTargetUrl(focusTarget, view, camera))
    setIframeKey((k) => k + 1)
  }

  const applyView = (nextView: ViewMode, nextCamera: CameraMode = camera) => {
    const leaving2d = view === '2d'
    setView(nextView)
    setCamera(nextCamera)
    try {
      const win = iframeRef.current?.contentWindow as BlueMapWindow | null
      const ready = Boolean(win?.bluemap?.mapViewer?.map)
      if (ready && win?.bluemap) {
        if (nextView === '2d' && typeof win.bluemap.setFlatView === 'function') {
          win.bluemap.setFlatView(0)
          return
        }
        if (nextView === '3d' && nextCamera === 'free' && typeof win.bluemap.setFreeFlight === 'function') {
          win.bluemap.setFreeFlight(0, 40)
          return
        }
        if (nextView === '3d' && nextCamera === 'perspective' && typeof win.bluemap.setPerspectiveView === 'function') {
          win.bluemap.setPerspectiveView(0)
          // BlueMap keeps the flat camera's zero angle, which would look top-down in 3D again.
          if (leaving2d) {
            const cm = win.bluemap.mapViewer?.controlsManager
            if (cm) {
              const spawn = spawnView('3d')
              cm.angle = spawn.angle
              cm.tilt = spawn.tilt
              cm.ortho = spawn.ortho
            }
            win.bluemap.updatePageAddress?.()
            win.bluemap.mapViewer?.updateLoadedMapArea?.()
          }
          return
        }
      }
    } catch {
      /* cross-origin fallback */
    }
    setSrc(mapUrl(nextView, nextCamera))
  }

  const handleCenter = () => {
    try {
      const win = iframeRef.current?.contentWindow as BlueMapWindow | null
      if (win?.bluemap) {
        if (typeof win.bluemap.resetCamera === 'function') {
          win.bluemap.resetCamera()
        }
        const cm = win.bluemap.mapViewer?.controlsManager
        if (cm && cm.position) {
          const spawn = spawnView(view)
          cm.position.set(0, 70, 0)
          cm.distance = spawn.distance
          cm.rotation = 0
          cm.angle = spawn.angle
          cm.tilt = spawn.tilt
          cm.ortho = spawn.ortho
          win.bluemap.updatePageAddress?.()
          win.bluemap.mapViewer?.updateLoadedMapArea?.()
        }
        return
      }
      if (win?.location) {
        win.location.hash = mapUrl(view, camera).replace('/map/', '')
        if (typeof win.bluemap?.loadPageAddress === 'function') {
          win.bluemap.loadPageAddress()
        }
        return
      }
    } catch {
      /* cross-origin fallback */
    }
    if (iframeRef.current) {
      setSrc(mapUrl(view, camera))
    }
  }

  const handleRefresh = () => {
    try {
      const win = iframeRef.current?.contentWindow as BlueMapWindow | null
      if (win?.bluemap?.mapViewer) {
        if (typeof win.bluemap.mapViewer.clearTileCache === 'function') {
          win.bluemap.mapViewer.clearTileCache()
        }
        if (typeof win.bluemap.mapViewer.updateLoadedMapArea === 'function') {
          win.bluemap.mapViewer.updateLoadedMapArea()
        }
        return
      }
    } catch {
      /* cross-origin fallback */
    }
    setLoading(true)
    setSrc(mapUrl(view, camera))
    setIframeKey((k) => k + 1)
  }

  const handlePopout = () => {
    const url = focusTarget ? mapTargetUrl(focusTarget, view, camera) : mapUrl(view, camera)
    window.open(url, '_blank', 'noopener,noreferrer')
  }

  const handleCopyFocus = async () => {
    if (!focusTarget) return
    const text = formatCoordinates(focusTarget.x, focusTarget.y ?? 70, focusTarget.z)
    try {
      await navigator.clipboard.writeText(text)
      setCopiedTarget(true)
      window.setTimeout(() => setCopiedTarget(false), 1800)
    } catch {
      /* clipboard unsupported */
    }
  }

  useEffect(() => {
    if (!visible) return
    const timer = setTimeout(() => setLoading(false), 2500)
    return () => clearTimeout(timer)
  }, [visible, iframeKey])

  return (
    <div className="map-page-shell">
      {/* Top Aero HUD Toolbar */}
      <div className="map-hud-bar">
        <div className="map-hud-group" role="group" aria-label="Map view">
          <span className="map-hud-label">{t('map.view')}</span>
          <div className="aero-tabs" style={{ marginBottom: 0 }}>
            <button
              type="button"
              className="aero-tab"
              aria-selected={view === '3d'}
              aria-pressed={view === '3d'}
              onClick={() => applyView('3d')}
              title="3D map with terrain relief and a horizon"
            >
              3D
            </button>
            <button
              type="button"
              className="aero-tab"
              aria-selected={view === '2d'}
              aria-pressed={view === '2d'}
              onClick={() => applyView('2d')}
              title="2D map, a flat top-down plan of the same world"
            >
              2D
            </button>
          </div>
        </div>

        {view === '3d' && (
          <>
            <div className="map-hud-divider" />
            <div className="map-hud-group" role="group" aria-label="3D camera">
              <span className="map-hud-label">{t('map.camera')}</span>
              <div className="aero-tabs" style={{ marginBottom: 0 }}>
                <button
                  type="button"
                  className="aero-tab"
                  aria-selected={camera === 'perspective'}
                  aria-pressed={camera === 'perspective'}
                  onClick={() => applyView('3d', 'perspective')}
                  title="3D perspective view with a horizon"
                >
                  {t('map.perspective')}
                </button>
                <button
                  type="button"
                  className="aero-tab"
                  aria-selected={camera === 'free'}
                  aria-pressed={camera === 'free'}
                  onClick={() => applyView('3d', 'free')}
                  title="Fly the camera freely around the world"
                >
                  {t('map.free')}
                </button>
              </div>
            </div>
          </>
        )}

        <div className="map-hud-divider" />

        <div className="map-hud-group">
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={handleCenter}
            title="Reset camera to world spawn (0, 0)"
          >
            {t('map.centerSpawn')}
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={handleRefresh}
            title="Reload live map tiles and player markers"
          >
            {t('map.refresh')}
          </button>
          <button
            type="button"
            className="btn btn-quiet btn-sm"
            onClick={handlePopout}
            title="Open the current map view in a full browser window"
          >
            {t('map.fullWindow')}
          </button>
        </div>

        <div className="map-hud-badges">
          {focusTarget && (
            <span
              className="aero-badge"
              data-tone="ok"
              style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}
              title="Focused map coordinates"
            >
              <span>
                {focusTarget.label ? `${focusTarget.label}: ` : ''}
                {formatCoordinates(focusTarget.x, focusTarget.y ?? 70, focusTarget.z)}
              </span>
              <button
                type="button"
                className="btn btn-quiet btn-sm"
                onClick={() => { void handleCopyFocus() }}
                style={{ padding: '1px 6px', minHeight: 0, fontSize: 11 }}
              >
                {copiedTarget ? 'Copied!' : 'Copy'}
              </button>
            </span>
          )}
          <span className="aero-badge" data-tone="info" title="BlueMap renders the central 2000x2000 blocks">
            {view === '2d' ? '2D' : '3D'} Area: 2000×2000
          </span>
          <span className="aero-badge" title="Server world border limit">
            World: 5000×5000
          </span>
        </div>
      </div>

      {/* Embedded map iframe container */}
      <div className="map-frame-wrapper">
        {loading && (
          <div className="map-loading-overlay">
            <div className="map-spinner" />
            <div className="map-loading-text">
              <h3>Connecting to Live {view === '2d' ? '2D' : '3D'} World…</h3>
              <p>Streaming terrain chunks, block geometry, and territory markers.</p>
            </div>
          </div>
        )}
        <iframe
          ref={iframeRef}
          key={iframeKey}
          src={src}
          className="map-iframe"
          title={`Minecraft Live ${view === '2d' ? '2D' : '3D'} World Map`}
          allow="fullscreen; accelerometer; gyroscope; xr-spatial-tracking"
          onLoad={() => setLoading(false)}
        />
      </div>

      {/* Bottom Aero Status Footnote */}
      <div className="map-hud-footer">
        <span>Active Private Territories are automatically outlined in cyan/blue on the map radar.</span>
        <span>
          {view === '2d'
            ? 'Drag left click to pan · Scroll to zoom · Top-down orthographic plan'
            : 'Drag left click to rotate · Right click to pan · Scroll to zoom'}
        </span>
      </div>
    </div>
  )
}
