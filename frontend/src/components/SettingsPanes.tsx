import { useState } from 'react'
import personalizationIcon from '../assets/icons/vista-personalization.webp'
import wallpaperIcon from '../assets/icons/vista-sidebar-1.webp'
import languageIcon from '../assets/icons/vista-search-globe.webp'
import soundIcon from '../assets/icons/vista-movie.webp'
import performanceIcon from '../assets/icons/vista-perf-center.webp'
import { useI18n } from '../lib/useI18n'
import LanguageControl from './LanguageControl'
import PerformanceControl from './PerformanceControl'
import SoundControl from './SoundControl'
import ThemeControl from './ThemeControl'
import WallpaperControl from './WallpaperControl'

const PANES = [
  { id: 'appearance', icon: personalizationIcon, Control: ThemeControl },
  { id: 'wallpaper', icon: wallpaperIcon, Control: WallpaperControl },
  { id: 'language', icon: languageIcon, Control: LanguageControl },
  { id: 'sound', icon: soundIcon, Control: SoundControl },
  { id: 'performance', icon: performanceIcon, Control: PerformanceControl },
] as const

/**
 * Settings as a System Preferences window: a row of sourced icons picks the pane.
 * Every pane stays mounted, because the controls also follow system and cross-tab changes.
 */
export default function SettingsPanes() {
  const { t } = useI18n()
  const [selected, setSelected] = useState<(typeof PANES)[number]['id']>('appearance')
  return (
    <div className="settings-content">
      <h1 className="visually-hidden">{t('settings.title')}</h1>
      <div className="prefs-toolbar" role="tablist" aria-label={t('settings.title')}>
        {PANES.map(({ id, icon }) => (
          <button key={id} type="button" role="tab" id={`prefs-tab-${id}`} aria-controls={`prefs-pane-${id}`}
            aria-selected={selected === id} className="prefs-tab" data-ui-sound="click" onClick={() => setSelected(id)}>
            <img src={icon} alt="" draggable={false} />
            <span>{t(`settings.${id}`)}</span>
          </button>
        ))}
      </div>
      {PANES.map(({ id, Control }) => (
        <section key={id} id={`prefs-pane-${id}`} role="tabpanel" aria-labelledby={`prefs-tab-${id}`} className="prefs-pane" hidden={selected !== id}>
          <p className="muted">{t(`settings.${id}Desc`)}</p>
          <div className="prefs-group"><Control /></div>
        </section>
      ))}
      <p className="settings-footnote">{t('settings.footnote')}</p>
    </div>
  )
}
