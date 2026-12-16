import { useAuth } from './auth/AuthContext'
import { AdminPage } from './pages/AdminPage'
import { LoginPage } from './pages/LoginPage'
import { StaffPage } from './pages/StaffPage'

export function App() {
  const { session, signOut } = useAuth()
  if (!session) return <LoginPage />

  const { user } = session
  return (
    <>
      <header className="row">
        <h1>Task Manager</h1>
        <span>
          {user.full_name} ({user.role}){' '}
          <button className="secondary" onClick={signOut}>
            Log out
          </button>
        </span>
      </header>
      {user.role === 'admin' ? <AdminPage /> : <StaffPage />}
    </>
  )
}
