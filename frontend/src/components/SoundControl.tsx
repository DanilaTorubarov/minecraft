import movieIcon from '../assets/icons/vista-movie.webp'
import { useSoundSetting } from '../lib/soundSetting'
import { useI18n } from '../lib/useI18n'

export default function SoundControl() {
  const { t } = useI18n()
  const [enabled, setEnabled] = useSoundSetting()

  return (
    <label className="theme-control">
      <img src={movieIcon} alt="" aria-hidden="true" />
      <span>{t('settings.soundLabel')}</span>
      <select
        value={enabled ? 'on' : 'off'}
        onChange={(event) => setEnabled(event.target.value === 'on')}
      >
        <option value="on">{t('settings.soundOn')}</option>
        <option value="off">{t('settings.soundOff')}</option>
      </select>
    </label>
  )
}
