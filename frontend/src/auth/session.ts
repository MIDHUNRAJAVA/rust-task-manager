import type { User } from '../api/types'

export interface Session {
  token: string
  user: User
}

const KEY = 'session'

export function loadSession(): Session | null {
  const raw = sessionStorage.getItem(KEY)
  return raw ? (JSON.parse(raw) as Session) : null
}

export function saveSession(session: Session) {
  sessionStorage.setItem(KEY, JSON.stringify(session))
}

export function clearSession() {
  sessionStorage.removeItem(KEY)
}
