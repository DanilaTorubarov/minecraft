import { WALLPAPER_PRESETS, useWallpaperSetting, type WallpaperPreference } from '../lib/wallpaper'
import { WALLPAPER_SOURCES } from '../lib/wallpaperSources'
import { useI18n } from '../lib/useI18n'

export default function WallpaperControl() {
  const { t } = useI18n()
  const [preference, setPreference] = useWallpaperSetting()

  return (
    <div className="wallpaper-grid" role="radiogroup" aria-label={t('settings.wallpaper')}>
      <button
        type="button"
        role="radio"
        aria-checked={preference === 'auto'}
        className="wallpaper-option wallpaper-option-auto"
        data-selected={preference === 'auto'}
        onClick={() => setPreference('auto')}
      >
        <span className="wallpaper-auto-preview" aria-hidden="true">
          <img src={WALLPAPER_SOURCES['asadal-stock-18']} alt="" loading="lazy" />
          <img src={WALLPAPER_SOURCES['night-park']} alt="" loading="lazy" />
        </span>
        <span className="wallpaper-option-label">{t('settings.wallpaper.auto')}</span>
      </button>
      {WALLPAPER_PRESETS.map((preset) => {
        const selected = preference === preset.id
        return (
          <button
            key={preset.id}
            type="button"
            role="radio"
            aria-checked={selected}
            className="wallpaper-option"
            data-selected={selected}
            onClick={() => setPreference(preset.id as WallpaperPreference)}
          >
            <img className="wallpaper-option-thumb" src={WALLPAPER_SOURCES[preset.id]} alt="" loading="lazy" />
            <span className="wallpaper-option-label">{t(preset.labelKey)}</span>
          </button>
        )
      })}
    </div>
  )
}
