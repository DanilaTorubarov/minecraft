import { Navigate, Route, Routes } from 'react-router'
import './assets/App.css'
import RequireAuth from './components/RequireAuth'
import Shell from './components/Shell'
import { AuthProvider } from './lib/AuthProvider'
import CabinetPage from './pages/CabinetPage'
import LoginPage from './pages/LoginPage'
import ForgotPasswordPage from './pages/ForgotPasswordPage'
import RegisterPage from './pages/RegisterPage'
import SecurityPage from './pages/SecurityPage'
import ConfirmEmailPage from './pages/ConfirmEmailPage'
import PrivacyPolicyPage from './pages/PrivacyPolicyPage'
import TermsPage from './pages/TermsPage'
import AboutPage from './pages/AboutPage'

function App() {
  return (
    <AuthProvider>
      <Routes>
        <Route element={<Shell />}>
          <Route path="/" element={<Navigate to="/cabinet" replace />} />
          <Route path="/register" element={<RegisterPage />} />
          <Route path="/login" element={<LoginPage />} />
          <Route path="/forgot-password" element={<ForgotPasswordPage />} />
          <Route path="/account/confirm-email" element={<ConfirmEmailPage />} />
          <Route path="/privacy" element={<PrivacyPolicyPage />} />
          <Route path="/terms" element={<TermsPage />} />
          <Route path="/about" element={<AboutPage />} />
          <Route path="/cabinet/security" element={<RequireAuth><SecurityPage /></RequireAuth>} />
          <Route
            path="/cabinet"
            element={
              <RequireAuth>
                <CabinetPage />
              </RequireAuth>
            }
          />
          {/* Nothing else exists yet, and a redirect beats a dead end. */}
          <Route path="*" element={<Navigate to="/" replace />} />
        </Route>
      </Routes>
    </AuthProvider>
  )
}

export default App
