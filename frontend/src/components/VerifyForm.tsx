import { useState, type FormEvent } from 'react'
import { latestEmailCode, verifyTwoFactor, type LoginChallenge } from '../api/auth'
import { useAuth } from '../auth/AuthContext'
import { useAction } from '../useAction'
import { Alert } from './Alert'

interface Props {
  challenge: LoginChallenge
  email: string
  onBack: () => void
}

export function VerifyForm({ challenge, email, onBack }: Props) {
  const { signIn } = useAuth()
  const [code, setCode] = useState('')
  const { busy, error, run } = useAction()

  function submit(event: FormEvent) {
    event.preventDefault()
    void run(async () => {
      const { access_token, user } = await verifyTwoFactor(challenge.login_challenge_id, code.trim())
      signIn({ token: access_token, user })
    })
  }

  function fillCode() {
    void run(async () => setCode((await latestEmailCode(email)).code))
  }

  return (
    <form onSubmit={submit}>
      <Alert kind="info">{challenge.message}</Alert>
      <label>
        Verification code
        <input
          value={code}
          onChange={(e) => setCode(e.target.value)}
          inputMode="numeric"
          autoComplete="one-time-code"
          autoFocus
          required
        />
      </label>
      <button disabled={busy}>{busy ? 'Please wait...' : 'Verify'}</button>
      <button type="button" className="secondary" onClick={onBack}>
        Back to login
      </button>
      {error && <Alert kind="error">{error}</Alert>}
      {import.meta.env.DEV && (
        <div className="dev-tools">
          <strong>Development helper</strong>
          <button type="button" className="secondary" disabled={busy} onClick={fillCode}>
            Fill code from email log
          </button>
        </div>
      )}
    </form>
  )
}
