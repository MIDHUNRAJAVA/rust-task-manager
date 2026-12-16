import { request } from './client'
import type { User } from './types'

export interface LoginChallenge {
  login_challenge_id: string
  expires_in_seconds: number
  message: string
}

export function login(email: string, password: string) {
  return request<LoginChallenge>('/auth/login', { method: 'POST', body: { email, password } })
}

export function verifyTwoFactor(login_challenge_id: string, code: string) {
  return request<{ access_token: string; user: User }>('/auth/verify-2fa', {
    method: 'POST',
    body: { login_challenge_id, code },
  })
}

// Development helpers: only called from buttons that are hidden in production builds.
export function seedUsers() {
  return request<{ users: User[] }>('/seed/users', { method: 'POST' })
}

export function latestEmailCode(email: string) {
  return request<{ code: string }>(`/dev/email-logs/latest?email=${encodeURIComponent(email)}`)
}
