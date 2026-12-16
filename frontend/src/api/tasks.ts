import { request } from './client'
import type { MyTasks, NewTask, Task } from './types'

export function listTasks() {
  return request<{ tasks: Task[] }>('/tasks', { auth: true })
}

export function createTask(task: NewTask) {
  return request<Task>('/tasks', { method: 'POST', body: task, auth: true })
}

export function assignTasks(task_ids: string[], assignee_email: string) {
  return request<{ assigned_count: number; tasks: Task[] }>('/tasks/assign', {
    method: 'POST',
    body: { task_ids, assignee_email },
    auth: true,
  })
}

export function viewMyTasks() {
  return request<MyTasks>('/tasks/view-my-tasks', { auth: true })
}
