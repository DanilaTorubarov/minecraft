import firewallOnIcon from '../assets/icons/vista-firewall-on.webp'
import { useI18n } from '../lib/useI18n'

function AuthProvenanceNote() {
  const { t } = useI18n()
  return (
    <div className="auth-provenance-note" role="note">
      <img src={firewallOnIcon} alt="" className="auth-provenance-icon" />
      <div className="auth-provenance-copy">
        <strong>{t('auth.disclaimerTitle')}</strong>
        <p>{t('auth.disclaimerBody')}</p>
      </div>
    </div>
  )
}

export default AuthProvenanceNote
