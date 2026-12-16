import { createContext, useContext, useEffect, useState, type ReactNode } from 'react'
import { setSessionExpiredHandler } from '../api/client'
import { clearSession, loadSession, saveSession, type Session } from './session'

interface Auth {
  session: Session | null
  expired: boolean
  signIn: (session: Session) => void
  signOut: () => void
}

const AuthContext = createContext<Auth | null>(null)

export function AuthProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState(loadSession)
  const [expired, setExpired] = useState(false)

  function signIn(next: Session) {
    saveSession(next)
    setSession(next)
    setExpired(false)
  }

  function signOut() {
    clearSession()
    setSession(null)
  }

  useEffect(() => {
    setSessionExpiredHandler(() => {
      signOut()
      setExpired(true)
    })
  }, [])

  return <AuthContext value={{ session, expired, signIn, signOut }}>{children}</AuthContext>
}

export function useAuth() {
  const auth = useContext(AuthContext)
  if (!auth) throw new Error('useAuth must be used inside AuthProvider')
  return auth
}
