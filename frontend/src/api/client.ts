import { loadSession } from '../auth/session'

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message)
  }
}

let onSessionExpired = () => {}

/** AuthProvider registers here to log the user out when a protected call returns 401. */
export function setSessionExpiredHandler(handler: () => void) {
  onSessionExpired = handler
}

interface Options {
  method?: 'GET' | 'POST'
  body?: unknown
  /** Protected routes send the JWT; public ones (login, 2FA, dev helpers) do not. */
  auth?: boolean
}

export async function request<T>(path: string, { method = 'GET', body, auth = false }: Options = {}): Promise<T> {
  const headers: Record<string, string> = {}
  if (body !== undefined) headers['Content-Type'] = 'application/json'
  if (auth) headers.Authorization = `Bearer ${loadSession()?.token ?? ''}`

  let response: Response
  try {
    response = await fetch(`/api${path}`, { method, headers, body: JSON.stringify(body) })
  } catch {
    throw new ApiError(0, 'Cannot reach the API. Check your connection.')
  }

  const data = await response.json().catch(() => null)
  if (!response.ok) {
    if (auth && response.status === 401) onSessionExpired()
    throw new ApiError(response.status, data?.error ?? `The API did not answer properly (${response.status}). Is the backend running?`)
  }
  return data as T
}

export function errorMessage(error: unknown): string {
  if (error instanceof ApiError && error.status === 403) {
    return `Permission denied (403): your role is not allowed to do this. API said: "${error.message}"`
  }
  return error instanceof Error ? error.message : 'Something went wrong'
}
