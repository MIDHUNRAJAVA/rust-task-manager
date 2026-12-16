import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { App } from './App'
import { AuthProvider } from './auth/AuthContext'
import { saveSession } from './auth/session'

const fetchMock = vi.fn<typeof fetch>()

const admin = { id: 'u1', full_name: 'Admin', email: 'admin@example.com', role: 'admin' as const }
const bond = { id: 'u2', full_name: 'James Bond', email: 'jamesbond@example.com', role: 'staff' as const }
const myTasks = {
  user: { email: bond.email, role: 'staff' },
  tasks: [{ id: 't1', title: 'Mock mission', status: 'todo', priority: 'high', assigned_to: bond.email }],
  summary: { total_assigned_tasks: 1 },
  cache: { hit: false },
}

/** Answers each request from a "METHOD /api/path" -> [status, body] table. */
function mockApi(routes: Record<string, [number, unknown]>) {
  fetchMock.mockImplementation(async (url, init) => {
    const key = `${init?.method} ${url}`
    const [status, body] = routes[key] ?? [404, { error: `no mock for ${key}` }]
    return Response.json(body, { status })
  })
}

function renderApp() {
  render(
    <AuthProvider>
      <App />
    </AuthProvider>,
  )
}

function type(label: string, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } })
}

beforeEach(() => vi.stubGlobal('fetch', fetchMock))
afterEach(() => {
  cleanup()
  sessionStorage.clear()
  fetchMock.mockReset()
})

test('login, then 2FA, then the task list from the API', async () => {
  mockApi({
    'POST /api/auth/login': [200, { login_challenge_id: 'c1', expires_in_seconds: 300, message: 'Code sent' }],
    'POST /api/auth/verify-2fa': [200, { access_token: 'jwt-1', user: bond }],
    'GET /api/tasks/view-my-tasks': [200, myTasks],
  })
  renderApp()

  type('Email', bond.email)
  type('Password', 'any-password')
  fireEvent.click(screen.getByRole('button', { name: 'Log in' }))

  await screen.findByText('Code sent')
  type('Verification code', '123456')
  fireEvent.click(screen.getByRole('button', { name: 'Verify' }))

  await screen.findByText('Mock mission')
  const [, verify, list] = fetchMock.mock.calls
  expect(JSON.parse(String(verify[1]?.body))).toEqual({ login_challenge_id: 'c1', code: '123456' })
  expect(list[1]?.headers).toMatchObject({ Authorization: 'Bearer jwt-1' })
})

test('admin creates and assigns a task, and sees it again after logging back in', async () => {
  saveSession({ token: 'jwt-1', user: admin })
  const task = { ...myTasks.tasks[0], description: '', assigned_to: null }
  const assigned = { ...task, assigned_to: bond.email }
  const routes: Record<string, [number, unknown]> = {
    'GET /api/tasks': [200, { tasks: [] }],
    'POST /api/tasks': [201, task],
    'POST /api/tasks/assign': [200, { assigned_count: 1, tasks: [assigned] }],
  }
  mockApi(routes)
  renderApp()
  await screen.findByText(/No tasks yet/)

  routes['GET /api/tasks'] = [200, { tasks: [task] }]
  type('Title', task.title)
  fireEvent.click(screen.getByRole('button', { name: 'Create task' }))
  fireEvent.click(await screen.findByLabelText(`Select ${task.title}`))
  routes['GET /api/tasks'] = [200, { tasks: [assigned] }]
  fireEvent.click(screen.getByRole('button', { name: 'Assign 1 selected to James Bond' }))
  await screen.findByRole('cell', { name: bond.email })

  fireEvent.click(screen.getByRole('button', { name: 'Log out' }))
  expect(sessionStorage.length).toBe(0)

  cleanup()
  saveSession({ token: 'jwt-3', user: admin })
  renderApp()
  await screen.findByRole('cell', { name: bond.email })
})

test('staff sees loading, then tasks, total and cache state from a single request', async () => {
  saveSession({ token: 'jwt-2', user: bond })
  let respond!: (response: Response) => void
  fetchMock.mockReturnValue(new Promise((resolve) => (respond = resolve)))
  renderApp()
  expect(screen.getByText('Loading tasks...')).toBeTruthy()

  respond(Response.json(myTasks))
  await screen.findByText('Mock mission')
  expect(screen.getByText('No (cache miss)')).toBeTruthy()
  expect(screen.queryByText('Loading tasks...')).toBeNull()
  expect(fetchMock).toHaveBeenCalledTimes(1)
})

test('shows the API error when tasks fail to load', async () => {
  saveSession({ token: 'jwt-2', user: bond })
  mockApi({ 'GET /api/tasks/view-my-tasks': [500, { error: 'database unavailable' }] })
  renderApp()
  expect((await screen.findByRole('alert')).textContent).toContain('database unavailable')
})

test('staff gets a clear message when creating a task returns 403', async () => {
  saveSession({ token: 'jwt-2', user: bond })
  mockApi({
    'GET /api/tasks/view-my-tasks': [200, myTasks],
    'POST /api/tasks': [403, { error: 'admin role required' }],
  })
  renderApp()
  await screen.findByText('Mock mission')

  type('Title', 'Not allowed')
  fireEvent.click(screen.getByRole('button', { name: 'Create task' }))
  expect((await screen.findByRole('alert')).textContent).toContain('Permission denied (403)')
})

test('a 401 on a protected call logs the user out', async () => {
  saveSession({ token: 'old', user: bond })
  mockApi({ 'GET /api/tasks/view-my-tasks': [401, { error: 'invalid token' }] })
  renderApp()
  await screen.findByText(/session expired/i)
  expect(screen.getByRole('button', { name: 'Log in' })).toBeTruthy()
  expect(sessionStorage.length).toBe(0)
})
