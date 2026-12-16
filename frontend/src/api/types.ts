export type Role = 'admin' | 'staff'
export type Priority = 'low' | 'medium' | 'high'
export type Status = 'todo' | 'in_progress' | 'done'

export interface User {
  id: string
  full_name: string
  email: string
  role: Role
}

/** The fields GET /tasks/view-my-tasks returns for each task. */
export interface TaskSummary {
  id: string
  title: string
  status: Status
  priority: Priority
  assigned_to: string | null
}

/** A full task, as returned by POST /tasks and POST /tasks/assign. */
export interface Task extends TaskSummary {
  description: string | null
  created_by_id: string
  assigned_to_id: string | null
  created_at: string
  updated_at: string
}

export interface NewTask {
  title: string
  description: string
  priority: Priority
}

export interface MyTasks {
  user: { email: string; role: Role }
  tasks: TaskSummary[]
  summary: { total_assigned_tasks: number }
  cache: { hit: boolean }
}
