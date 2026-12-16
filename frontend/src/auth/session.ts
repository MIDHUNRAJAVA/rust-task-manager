import type { Task, User } from '../api/types'

export interface Session {
  token: string
  user: User
}

const KEY = 'session'
const TASKS_KEY = 'admin-tasks'

export function loadSession(): Session | null {
  const raw = sessionStorage.getItem(KEY)
  return raw ? (JSON.parse(raw) as Session) : null
}

export function saveSession(session: Session) {
  sessionStorage.setItem(KEY, JSON.stringify(session))
}

/** Tasks the API returned to this admin. The API has no "list all" endpoint, so a refresh reads them from here. */
export function loadTasks(): Task[] {
  return JSON.parse(sessionStorage.getItem(TASKS_KEY) ?? '[]') as Task[]
}

export function saveTasks(tasks: Task[]) {
  sessionStorage.setItem(TASKS_KEY, JSON.stringify(tasks))
}

export function clearSession() {
  sessionStorage.removeItem(KEY)
  sessionStorage.removeItem(TASKS_KEY)
}
