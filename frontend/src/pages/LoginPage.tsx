import { useState, type FormEvent } from 'react'
import { login, seedUsers, type LoginChallenge } from '../api/auth'
import { useAuth } from '../auth/AuthContext'
import { Alert } from '../components/Alert'
import { VerifyForm } from '../components/VerifyForm'
import { useAction } from '../useAction'

export function LoginPage() {
  const { expired } = useAuth()
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [challenge, setChallenge] = useState<LoginChallenge | null>(null)
  const [seeded, setSeeded] = useState('')
  const { busy, error, run } = useAction()

  function submit(event: FormEvent) {
    event.preventDefault()
    void run(async () => {
      setChallenge(await login(email, password))
      setPassword('')
    })
  }

  function createDemoUsers() {
    setSeeded('')
    void run(async () => {
      const { users } = await seedUsers()
      setSeeded(users.map((user) => user.email).join(', '))
    })
  }

  if (challenge) {
    return (
      <main className="card narrow">
        <h1>Two-factor check</h1>
        <VerifyForm challenge={challenge} email={email} onBack={() => setChallenge(null)} />
      </main>
    )
  }

  return (
    <main className="card narrow">
      <h1>Log in</h1>
      {expired && <Alert kind="info">Your session expired. Please log in again.</Alert>}
      <form onSubmit={submit}>
        <label>
          Email
          <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="username" required />
        </label>
        <label>
          Password
          <input
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoComplete="current-password"
            required
          />
        </label>
        <button disabled={busy}>{busy ? 'Please wait...' : 'Log in'}</button>
        {error && <Alert kind="error">{error}</Alert>}
      </form>
      {import.meta.env.DEV && (
        <div className="dev-tools">
          <strong>Development helper</strong>
          <button type="button" className="secondary" disabled={busy} onClick={createDemoUsers}>
            Create demo users
          </button>
          {seeded && <Alert kind="success">Ready: {seeded}. Passwords are set in backend/.env.</Alert>}
        </div>
      )}
    </main>
  )
}
