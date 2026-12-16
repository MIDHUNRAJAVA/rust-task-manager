import { useState, type FormEvent } from 'react'
import { createTask } from '../api/tasks'
import type { Priority, Task } from '../api/types'
import { useAction } from '../useAction'
import { Alert } from './Alert'

export function TaskForm({ onCreated }: { onCreated?: (task: Task) => void }) {
  const [title, setTitle] = useState('')
  const [description, setDescription] = useState('')
  const [priority, setPriority] = useState<Priority>('medium')
  const [created, setCreated] = useState('')
  const { busy, error, run } = useAction()

  function submit(event: FormEvent) {
    event.preventDefault()
    setCreated('')
    void run(async () => {
      const task = await createTask({ title, description, priority })
      setCreated(task.title)
      setTitle('')
      setDescription('')
      setPriority('medium')
      onCreated?.(task)
    })
  }

  return (
    <form onSubmit={submit}>
      <label>
        Title
        <input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={200} required />
      </label>
      <label>
        Description
        <textarea value={description} onChange={(e) => setDescription(e.target.value)} rows={2} />
      </label>
      <label>
        Priority
        <select value={priority} onChange={(e) => setPriority(e.target.value as Priority)}>
          <option value="low">Low</option>
          <option value="medium">Medium</option>
          <option value="high">High</option>
        </select>
      </label>
      <button disabled={busy}>{busy ? 'Creating...' : 'Create task'}</button>
      {error && <Alert kind="error">{error}</Alert>}
      {created && <Alert kind="success">Created "{created}".</Alert>}
    </form>
  )
}
