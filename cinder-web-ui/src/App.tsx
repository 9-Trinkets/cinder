import { Routes, Route, Navigate, Outlet } from 'react-router-dom'
import { AuthProvider, useAuth } from './auth'
import { I18nProvider } from './i18n'
import { ToastProvider } from './components/Toast'
import ErrorBoundary from './components/ErrorBoundary'
import LoginPage from './pages/LoginPage'
import GamesPage from './pages/GamesPage'
import PackDetailPage from './pages/PackDetailPage'
import GamePage from './pages/GamePage'
import AdminUsersPage from './pages/AdminUsersPage'
import AdminHomePage from './pages/AdminHomePage'
import GenerationHealthPage from './pages/GenerationHealthPage'
import PlayerChoicesPage from './pages/PlayerChoicesPage'
import PlayInspectorPage from './pages/PlayInspectorPage'

function ProtectedRoute({ children }: { children: React.ReactNode }) {
  const { token } = useAuth()
  if (!token) return <Navigate to="/login" replace />
  return <>{children}</>
}

function RedirectIfLoggedIn() {
  const { token } = useAuth()
  if (token) return <Navigate to="/games" replace />
  return <LoginPage />
}

function AdminSignIn() {
  const { token } = useAuth()
  return token ? <Outlet /> : <LoginPage />
}

export default function App() {
  return (
    <AuthProvider>
      <I18nProvider>
        <ToastProvider>
          <ErrorBoundary>
            <Routes>
              <Route path="/login" element={<RedirectIfLoggedIn />} />
              <Route path="/zh-TW" element={<RedirectIfLoggedIn />} />
              <Route path="/zh-TW/login" element={<RedirectIfLoggedIn />} />
              <Route path="/en" element={<RedirectIfLoggedIn />} />
              <Route path="/en/login" element={<RedirectIfLoggedIn />} />
              <Route path="/games" element={<ProtectedRoute><GamesPage /></ProtectedRoute>} />
              <Route path="/games/pack/:packId" element={<ProtectedRoute><PackDetailPage /></ProtectedRoute>} />
              <Route path="/games/:id" element={<ProtectedRoute><GamePage /></ProtectedRoute>} />
              <Route path="/admin" element={<AdminSignIn />}>
                <Route index element={<AdminHomePage />} />
                <Route path="generation" element={<GenerationHealthPage />} />
                <Route path="choices" element={<PlayerChoicesPage />} />
                <Route path="users" element={<AdminUsersPage />} />
                <Route path="users/:id" element={<AdminUsersPage />} />
                <Route path="users/:id/plays/:snapshotId" element={<PlayInspectorPage source="plays" />} />
                <Route path="users/:id/bookmarks/:snapshotId" element={<PlayInspectorPage source="bookmarks" />} />
              </Route>
              <Route path="*" element={<Navigate to="/login" replace />} />
            </Routes>
          </ErrorBoundary>
        </ToastProvider>
      </I18nProvider>
    </AuthProvider>
  )
}
