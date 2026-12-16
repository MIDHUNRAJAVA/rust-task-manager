import { useEffect, useState } from 'react'
import { viewMyTasks } from '../api/tasks'
import type { MyTasks } from '../api/types'
import { Alert } from '../components/Alert'
import { TaskForm } from '../components/TaskForm'
import { TaskTable } from '../components/TaskTable'
import { useAction } from '../useAction'

export function StaffPage() {
  const [data, setData] = useState<MyTasks | null>(null)
  const { busy, error, run } = useAction()

  const load = () => run(async () => setData(await viewMyTasks()))

  useEffect(() => {
    void load()
  }, [])

  return (
    <main>
      <section className="card">
        <div className="row">
          <h2>My tasks</h2>
          <button onClick={load} disabled={busy}>
            {busy ? 'Loading...' : 'Refresh'}
          </button>
        </div>
        {error && <Alert kind="error">{error}</Alert>}
        {!data && !error && <p role="status">Loading tasks...</p>}
        {data && (
          <>
            <p>
              Total assigned: <strong>{data.summary.total_assigned_tasks}</strong> | Served from cache:{' '}
              <strong>{data.cache.hit ? 'Yes (cache hit)' : 'No (cache miss)'}</strong>
            </p>
            {data.tasks.length === 0 ? (
              <p className="muted">No tasks are assigned to you yet.</p>
            ) : (
              <TaskTable tasks={data.tasks} />
            )}
          </>
        )}
      </section>

      <section className="card">
        <h2>Try to create a task</h2>
        <p className="muted">Only admins can create tasks. This sends a real request so you can see the API refuse it.</p>
        <TaskForm />
      </section>
    </main>
  )
}
