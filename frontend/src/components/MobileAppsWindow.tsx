import type { ReactNode } from 'react'
import closeAllIcon from '../assets/icons/oxygen-close-all.png'
import { useI18n } from '../lib/useI18n'

export type MobileApp = {
  id: string
  title: string
  icon: ReactNode
  isOpen: boolean
  action: () => void
  badge?: string | number | null
}

/** The phone launcher: an Applications folder window in icon view. */
export default function MobileAppsWindow({ apps, onOpen, onClose, onCloseAll }: {
  apps: MobileApp[]
  onOpen: (app: MobileApp) => void
  onClose?: () => void
  onCloseAll?: () => void
}) {
  const { t } = useI18n()
  return (
    <section className="apps-window" aria-label={t('nav.applications')}>
      <div className="apps-window-bar">
        {onClose && <button type="button" className="window-light light-close" data-ui-sound="close" onClick={onClose} aria-label={t('shell.mobileCloseApps')} />}
        <h2>{t('nav.applications')}</h2>
        {onCloseAll && (
          <button type="button" className="btn btn-sm" data-ui-sound="close" onClick={onCloseAll}>
            <img src={closeAllIcon} alt="" width={14} height={14} />
            {t('nav.closeAll')}
          </button>
        )}
      </div>
      <div className="apps-window-grid">
        {apps.map((app) => (
          <button key={app.id} type="button" className="apps-window-item" data-open={app.isOpen} onClick={() => onOpen(app)}>
            <span className="apps-window-icon">
              {app.icon}
              {app.badge ? <em className="dock-badge">{app.badge}</em> : null}
            </span>
            <span className="apps-window-label">{app.title}</span>
          </button>
        ))}
      </div>
      <footer className="apps-window-status">{t('nav.applicationsCount', { count: apps.length })}</footer>
    </section>
  )
}
