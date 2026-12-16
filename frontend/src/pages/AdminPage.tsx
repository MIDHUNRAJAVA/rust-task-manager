import { useEffect, useState } from 'react'
import { assignTasks, listTasks } from '../api/tasks'
import type { Task } from '../api/types'
import { Alert } from '../components/Alert'
import { TaskForm } from '../components/TaskForm'
import { TaskTable } from '../components/TaskTable'
import { useAction } from '../useAction'

const ASSIGNEE = { name: 'James Bond', email: 'jamesbond@example.com' }

export function AdminPage() {
  const [tasks, setTasks] = useState<Task[] | null>(null)
  const [selected, setSelected] = useState<string[]>([])
  const [assignedCount, setAssignedCount] = useState(0)
  const list = useAction()
  const { busy, error, run } = useAction()

  const load = () => list.run(async () => setTasks((await listTasks()).tasks))

  useEffect(() => {
    void load()
  }, [])

  function toggle(id: string) {
    setSelected((ids) => (ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id]))
  }

  function assignSelected() {
    setAssignedCount(0)
    void run(async () => {
      const result = await assignTasks(selected, ASSIGNEE.email)
      setAssignedCount(result.assigned_count)
      setSelected([])
      await load()
    })
  }

  return (
    <main>
      <section className="card">
        <h2>Create task</h2>
        <TaskForm onCreated={load} />
      </section>

      <section className="card">
        <h2>Assign tasks</h2>
        {list.error && <Alert kind="error">{list.error}</Alert>}
        {!tasks && !list.error && <p role="status">Loading tasks...</p>}
        {tasks?.length === 0 && <p>No tasks yet. Create one above.</p>}
        {tasks && tasks.length > 0 && (
          <>
            <TaskTable tasks={tasks} selected={selected} onToggle={toggle} />
            <button onClick={assignSelected} disabled={selected.length === 0 || busy}>
              {busy ? 'Assigning...' : `Assign ${selected.length} selected to ${ASSIGNEE.name}`}
            </button>
          </>
        )}
        {error && <Alert kind="error">{error}</Alert>}
        {assignedCount > 0 && (
          <Alert kind="success">
            Assigned {assignedCount} task(s) to {ASSIGNEE.name} ({ASSIGNEE.email}).
          </Alert>
        )}
      </section>
    </main>
  )
}
