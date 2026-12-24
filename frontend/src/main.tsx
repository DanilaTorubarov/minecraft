import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { BrowserRouter } from 'react-router-dom'
import 'normalize.css'
import './index.css'
import App from './App.tsx'
import { installInterfaceSounds } from './lib/sounds'

// If the map route is ever missing on the proxy, its iframe receives this very page.
// Starting the app there would open another map, and another, without end.
const insideMapFrame = window.self !== window.top && window.location.pathname.startsWith('/map')

if (!insideMapFrame) {
  const disposeSounds = installInterfaceSounds()
  if (import.meta.hot) import.meta.hot.dispose(disposeSounds)

  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <BrowserRouter>
        <App />
      </BrowserRouter>
    </StrictMode>,
  )
}
