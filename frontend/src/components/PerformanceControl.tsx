import pc2Icon from '../assets/icons/vista-pc-2.webp'
import { useLowPerformanceSetting } from '../lib/performanceSetting'
import { useI18n } from '../lib/useI18n'

export default function PerformanceControl() {
  const { t } = useI18n()
  const [effective, setManual, autoInGame, setAutoInGame, isAutoActive] = useLowPerformanceSetting()

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <label className="theme-control">
        <img src={pc2Icon} alt="" aria-hidden="true" />
        <span>{t('settings.perfManual')}</span>
        <select
          value={effective && !isAutoActive ? 'on' : 'off'}
          onChange={(event) => setManual(event.target.value === 'on')}
          aria-label={t('settings.perfManual')}
        >
          <option value="off">{t('settings.perfOff')}</option>
          <option value="on">{t('settings.perfOn')}</option>
        </select>
      </label>

      <label className="theme-control">
        <img src={pc2Icon} alt="" aria-hidden="true" />
        <span>{t('settings.perfAuto')}</span>
        <select
          value={autoInGame ? 'on' : 'off'}
          onChange={(event) => setAutoInGame(event.target.value === 'on')}
          aria-label={t('settings.perfAuto')}
        >
          <option value="on">{t('settings.perfAutoOn')}</option>
          <option value="off">{t('settings.perfAutoOff')}</option>
        </select>
      </label>

      {isAutoActive && (
        <div
          className="note"
          data-tone="ok"
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 8,
            margin: 0,
            padding: '8px 12px',
            fontSize: 12,
            fontWeight: 600,
          }}
        >
          <img src={pc2Icon} alt="" aria-hidden="true" style={{ width: 18, height: 18, objectFit: 'contain' }} />
          <span>{t('settings.perfInGameActive')}</span>
        </div>
      )}
    </div>
  )
}
