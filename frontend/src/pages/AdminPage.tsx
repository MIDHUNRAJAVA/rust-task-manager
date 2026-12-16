import { useEffect, useState } from 'react'
import { assignTasks } from '../api/tasks'
import { loadTasks, saveTasks } from '../auth/session'
import { Alert } from '../components/Alert'
import { TaskForm } from '../components/TaskForm'
import { TaskTable } from '../components/TaskTable'
import { useAction } from '../useAction'

const ASSIGNEE = { name: 'James Bond', email: 'jamesbond@example.com' }

export function AdminPage() {
  const [tasks, setTasks] = useState(loadTasks)
  const [selected, setSelected] = useState<string[]>([])
  const [assignedCount, setAssignedCount] = useState(0)
  const { busy, error, run } = useAction()

  useEffect(() => saveTasks(tasks), [tasks])

  function toggle(id: string) {
    setSelected((ids) => (ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id]))
  }

  function assignSelected() {
    setAssignedCount(0)
    void run(async () => {
      const result = await assignTasks(selected, ASSIGNEE.email)
      setTasks((old) => old.map((task) => result.tasks.find((updated) => updated.id === task.id) ?? task))
      setAssignedCount(result.assigned_count)
      setSelected([])
    })
  }

  return (
    <main>
      <section className="card">
        <h2>Create task</h2>
        <TaskForm onCreated={(task) => setTasks((old) => [...old, task])} />
      </section>

      <section className="card">
        <h2>Assign tasks</h2>
        <p className="muted">Tasks you created in this session.</p>
        {tasks.length === 0 ? (
          <p>No tasks yet. Create one above.</p>
        ) : (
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
