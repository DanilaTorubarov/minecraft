import { useCallback, useEffect, useRef, useState } from 'react'
import { formatTime, readPlayerSettings, TRACKS, writePlayerSettings, type PlayerSettings } from '../lib/player'
import { TRACK_SOURCES } from '../lib/playerSources'
import { useI18n } from '../lib/useI18n'

interface MusicPlayerProps {
  embedded?: boolean
  mobileOpen?: boolean
  onToggleMobile?: () => void
  showDefaultToggle?: boolean
}

// Desktop transport; mobile keeps the controls behind a compact toggle unless embedded in a window.
export default function MusicPlayer({
  embedded = false,
  mobileOpen: controlledMobileOpen,
  onToggleMobile,
  showDefaultToggle = true,
}: MusicPlayerProps = {}) {
  const { t } = useI18n()
  const [settings, setSettings] = useState<PlayerSettings>(readPlayerSettings)
  const [playing, setPlaying] = useState(false)
  const [loop, setLoop] = useState(true)
  const [shuffle, setShuffle] = useState(false)
  const [time, setTime] = useState(0)
  const [duration, setDuration] = useState(0)
  const [creditsOpen, setCreditsOpen] = useState(false)
  const [internalMobileOpen, setInternalMobileOpen] = useState(false)
  const isControlled = controlledMobileOpen !== undefined
  const mobileOpen = isControlled ? controlledMobileOpen : internalMobileOpen
  const toggleMobile = useCallback(() => {
    if (onToggleMobile) onToggleMobile()
    else setInternalMobileOpen((v) => !v)
    setCreditsOpen(false)
  }, [onToggleMobile])
  const [pageVisible, setPageVisible] = useState(() => !document.hidden)
  const audioRef = useRef<HTMLAudioElement>(null)
  const playerRef = useRef<HTMLElement>(null)
  const creditsRef = useRef<HTMLButtonElement>(null)
  const toggleRef = useRef<HTMLButtonElement>(null)
  const wantsPlayback = useRef(false)

  const track = TRACKS[settings.track]
  const trackSrc = TRACK_SOURCES[track.id]

  useEffect(() => { writePlayerSettings(settings) }, [settings])

  useEffect(() => {
    const audio = audioRef.current
    if (audio !== null) {
      audio.volume = settings.volume
      audio.muted = settings.muted
    }
  }, [settings.volume, settings.muted])

  // Retain playback intent across source changes; paused tracks stay paused.
  useEffect(() => {
    const audio = audioRef.current
    if (audio !== null && wantsPlayback.current) {
      void audio.play().catch(() => { /* Autoplay or a superseded source change. */ })
    }
  }, [settings.track])

  useEffect(() => {
    const sync = () => setPageVisible(!document.hidden)
    document.addEventListener('visibilitychange', sync)
    return () => document.removeEventListener('visibilitychange', sync)
  }, [])

  useEffect(() => {
    if (!mobileOpen || embedded) return
    const keyboard = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape' && !creditsOpen && window.matchMedia('(max-width: 760px)').matches) {
        toggleMobile()
        toggleRef.current?.focus()
      }
    }
    document.addEventListener('keydown', keyboard)
    return () => document.removeEventListener('keydown', keyboard)
  }, [mobileOpen, creditsOpen, toggleMobile, embedded])

  useEffect(() => {
    if (!creditsOpen) return
    const dismiss = (event: globalThis.PointerEvent) => {
      if (event.target instanceof Node && !playerRef.current?.contains(event.target)) setCreditsOpen(false)
    }
    const keyboard = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape') {
        setCreditsOpen(false)
        creditsRef.current?.focus()
      }
    }
    document.addEventListener('pointerdown', dismiss)
    document.addEventListener('keydown', keyboard)
    return () => {
      document.removeEventListener('pointerdown', dismiss)
      document.removeEventListener('keydown', keyboard)
    }
  }, [creditsOpen])

  function togglePlay() {
    const audio = audioRef.current
    if (audio === null) return
    if (audio.paused) {
      wantsPlayback.current = true
      void audio.play().catch(() => { /* Button stays on Play if refused. */ })
    } else {
      wantsPlayback.current = false
      audio.pause()
    }
  }

  function stop() {
    wantsPlayback.current = false
    const audio = audioRef.current
    if (audio !== null) {
      audio.pause()
      audio.currentTime = 0
    }
    setTime(0)
    setPlaying(false)
  }

  function step(delta: number) {
    setSettings((current) => {
      if (shuffle && delta > 0 && TRACKS.length > 1) {
        let next = current.track
        while (next === current.track) {
          next = Math.floor(Math.random() * TRACKS.length)
        }
        return { ...current, track: next }
      }
      return {
        ...current,
        track: (current.track + delta + TRACKS.length) % TRACKS.length,
      }
    })
  }

  const progressRow = (
      <div className="music-progress-row">
      <input className="music-progress" type="range" min={0} max={Math.max(1, Math.floor(duration))} step={1}
        value={Math.min(time, Math.floor(duration))} disabled={duration === 0} aria-label={t('music.seek')}
        onChange={(event) => {
          if (audioRef.current !== null && duration > 0) {
            const next = Number(event.target.value)
            audioRef.current.currentTime = next
            setTime(next)
          }
        }} />
      <span className="music-time">{formatTime(time)} / {formatTime(duration)}</span>
    </div>
  )

  return (
    <>
    {!embedded && showDefaultToggle && (
      <button ref={toggleRef} type="button" className="btn music-mobile-toggle"
        aria-controls="music-player" aria-expanded={mobileOpen}
        onClick={toggleMobile}>
        {mobileOpen ? t('nav.hideMusic') : t('nav.music')}
      </button>
    )}
    <aside id="music-player" ref={playerRef} className={embedded ? 'music-player music-player-window' : 'music-player'} data-mobile-open={embedded || mobileOpen} data-playing={playing} data-visible={pageVisible} aria-label={t('music.ariaPlayer')}>
      <audio
        ref={audioRef}
        src={trackSrc}
        loop={loop}
        preload="metadata"
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
        onTimeUpdate={(event) => setTime(event.currentTarget.currentTime)}
        onEmptied={() => { setTime(0); setDuration(0) }}
        onLoadedMetadata={(event) => {
          const length = event.currentTarget.duration
          setDuration(Number.isFinite(length) ? length : 0)
        }}
        onEnded={() => { wantsPlayback.current = true; step(1) }}
        onError={() => { wantsPlayback.current = false; setPlaying(false) }}
      />
      {embedded ? (
        <div className="music-lcd">
          <span className="music-visualizer" aria-hidden="true"><i /><i /><i /><i /><i /></span>
          <div className="music-now-meta">
            <strong>{track.title}</strong>
            <span>{track.artist}</span>
          </div>
          <button ref={creditsRef} type="button" className="music-credits-toggle"
            aria-expanded={creditsOpen} aria-controls="music-credits"
            onClick={() => setCreditsOpen((value) => !value)}>{t('music.credits')}</button>
          {progressRow}
        </div>
      ) : (
        <div className="music-header">
          <span className="music-visualizer" aria-hidden="true"><i /><i /><i /><i /><i /></span>
          <label className="music-track-select">
            <span className="visually-hidden">{t('music.chooseTrack')}</span>
            <select value={settings.track} title={track.title + ' — ' + track.artist}
              onChange={(event) => setSettings((current) => ({ ...current, track: Number(event.target.value) }))}>
              {TRACKS.map((entry, index) => (
                <option key={entry.id} value={index}>{entry.title} — {entry.artist}</option>
              ))}
            </select>
          </label>
          <button ref={creditsRef} type="button" className="music-credits-toggle"
            aria-expanded={creditsOpen} aria-controls="music-credits"
            onClick={() => setCreditsOpen((value) => !value)}>{t('music.credits')}</button>
        </div>
      )}
      <div className="music-controls">
        <button type="button" className="music-btn" onClick={() => step(-1)} aria-label={t('music.prev')} title={t('music.prev')}>
          <span className="music-glyph glyph-prev" aria-hidden="true" />
        </button>
        <button type="button" className="music-btn music-play" onClick={togglePlay} aria-label={playing ? t('music.pause') : t('music.play')} title={playing ? t('music.pause') : t('music.play')}>
          <span className={'music-glyph ' + (playing ? 'glyph-pause' : 'glyph-play')} aria-hidden="true" />
        </button>
        <button type="button" className="music-btn" onClick={stop} aria-label={t('music.stop')} title={t('music.stopTitle')}>
          <span className="music-glyph glyph-stop" aria-hidden="true" />
        </button>
        <button type="button" className="music-btn" onClick={() => step(1)} aria-label={t('music.next')} title={t('music.next')}>
          <span className="music-glyph glyph-next" aria-hidden="true" />
        </button>
        <button type="button" className="music-btn music-mute" onClick={() => setSettings((current) => ({ ...current, muted: !current.muted }))}
          aria-pressed={settings.muted} aria-label={settings.muted ? t('music.unmute') : t('music.mute')} title={settings.muted ? t('music.unmute') : t('music.mute')}>
          <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M2 6h2.6L8.4 3v10L4.6 10H2z" fill="currentColor" />{settings.muted ? <path d="m11 6 3.6 4m0-4L11 10" /> : <path d="M11 5.6a3.4 3.4 0 0 1 0 4.8M12.9 3.8a6 6 0 0 1 0 8.4" />}</svg>
        </button>
        <label className="music-volume-control">
          <span className="visually-hidden">{t('music.volume')}</span>
          <input className="music-volume" type="range" min={0} max={1} step={0.05} value={settings.volume}
            onChange={(event) => setSettings((current) => ({ ...current, volume: Number(event.target.value), muted: false }))} />
        </label>
        <button type="button" className="music-btn music-loop" onClick={() => setLoop((value) => !value)}
          aria-pressed={loop} aria-label={loop ? t('music.loopOn') : t('music.loopOff')} title={t('music.loopTitle')}>
          <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M3 9V7a2.5 2.5 0 0 1 2.5-2.5H13M10.8 2.2 13 4.5l-2.2 2.3M13 7v2a2.5 2.5 0 0 1-2.5 2.5H3m2.2 2.3L3 11.5l2.2-2.3" /></svg>
        </button>
        <button type="button" className="music-btn music-loop" onClick={() => setShuffle((value) => !value)}
          aria-pressed={shuffle} aria-label={t('music.shuffle')} title={t('music.shuffle')}>
          <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M2 4.5h2.6l5.6 7H14M2 11.5h2.6L6 9.8M8.8 6.2l1.4-1.7H14M12 2.5l2 2-2 2m0 3 2 2-2 2" /></svg>
        </button>
      </div>
      {!embedded && progressRow}
      {creditsOpen && (
        <div id="music-credits" className="music-credits-panel">
          <p><strong>{track.title}</strong></p>
          <p>{track.artist}</p>
          <p className="music-credit">{track.credit}</p>
        </div>
      )}
      {embedded && (
        <ul className="music-playlist" aria-label={t('music.chooseTrack')}>
          {TRACKS.map((entry, index) => {
            const active = settings.track === index
            return (
              <li key={entry.id}>
                <button
                  type="button"
                  className={`music-playlist-item${active ? ' is-active' : ''}`}
                  aria-current={active ? 'true' : undefined}
                  onClick={() => {
                    setSettings((current) => ({ ...current, track: index }))
                    wantsPlayback.current = true
                    void audioRef.current?.play().catch(() => {})
                  }}
                >
                  <span className="music-playlist-num">{String(index + 1).padStart(2, '0')}</span>
                  <span className="music-playlist-copy">
                    <strong>{entry.title}</strong>
                    <small>{entry.artist}</small>
                  </span>
                  {active && <span className="music-playlist-dot" aria-hidden="true" />}
                </button>
              </li>
            )
          })}
        </ul>
      )}
    </aside>
    </>
  )
}
