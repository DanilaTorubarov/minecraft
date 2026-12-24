import type { ReactNode } from 'react'

type Props = {
  /** Sourced artwork URL, or a ready element such as a player head. */
  icon?: string | ReactNode
  title: ReactNode
  /** Small badges that sit beside the title. */
  badge?: ReactNode
  subtitle?: ReactNode
  /** Balances and actions, aligned to the end of the header. */
  children?: ReactNode
}

/** The one header every app window uses. See frontend/DESIGN_RULES.md. */
export default function PageHero({ icon, title, badge, subtitle, children }: Props) {
  return (
    <header className="page-hero">
      {typeof icon === 'string' ? <img src={icon} alt="" className="page-hero-icon" draggable={false} /> : icon}
      <div className="page-hero-copy">
        <div className="page-hero-title">
          <h1>{title}</h1>
          {badge}
        </div>
        {subtitle && <p className="page-sub">{subtitle}</p>}
      </div>
      {children && <div className="page-hero-actions">{children}</div>}
    </header>
  )
}
