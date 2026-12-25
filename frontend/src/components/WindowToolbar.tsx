import { useContext, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { WindowStatusContext } from '../lib/windowStatus'

type Props = {
  /** The page heading. The title bar already shows the app name, so it is read aloud only, unless `titled`. */
  title: ReactNode
  /** Show the heading in the toolbar: for a clan, a player or a game, whose name the title bar does not carry. */
  titled?: boolean
  /** Sourced artwork URL, or a ready element such as a player head. Shown with a visible heading. */
  icon?: string | ReactNode
  badge?: ReactNode
  /** One line of help. It goes to the window's status bar. */
  status?: ReactNode
  /** A back button that comes before the heading. */
  leading?: ReactNode
  /** A segmented control that switches views. */
  tabs?: ReactNode
  /** Balances and actions, aligned to the end of the toolbar. */
  children?: ReactNode
}

/** The unified toolbar under a window's title bar. See frontend/DESIGN_RULES.md. */
export default function WindowToolbar({ title, titled = false, icon, badge, status, leading, tabs, children }: Props) {
  const statusBar = useContext(WindowStatusContext)
  return (
    <>
      {!titled && <h1 className="visually-hidden">{title}</h1>}
      {status && statusBar && createPortal(status, statusBar)}
      {(titled || badge || tabs || children) && (
        <header className="window-toolbar">
          {leading}
          {titled && (
            <div className="window-toolbar-title">
              {typeof icon === 'string' ? <img src={icon} alt="" draggable={false} /> : icon}
              <h1>{title}</h1>
              {badge}
            </div>
          )}
          {tabs}
          {!titled && badge}
          {children && <div className="window-toolbar-actions">{children}</div>}
        </header>
      )}
    </>
  )
}
