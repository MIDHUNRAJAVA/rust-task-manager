import type { Task, TaskSummary } from '../api/types'

interface Props {
  tasks: (TaskSummary & Partial<Pick<Task, 'description'>>)[]
  /** Pass both to show a checkbox on each row. */
  selected?: string[]
  onToggle?: (id: string) => void
}

export function TaskTable({ tasks, selected, onToggle }: Props) {
  return (
    <div className="table-wrap">
      <table>
        <thead>
          <tr>
            {onToggle && <th>Select</th>}
            <th>Title</th>
            <th>Status</th>
            <th>Priority</th>
            <th>Assigned to</th>
          </tr>
        </thead>
        <tbody>
          {tasks.map((task) => (
            <tr key={task.id}>
              {onToggle && (
                <td>
                  <input
                    type="checkbox"
                    aria-label={`Select ${task.title}`}
                    checked={selected?.includes(task.id) ?? false}
                    onChange={() => onToggle(task.id)}
                  />
                </td>
              )}
              <td>
                {task.title}
                {task.description && <div className="muted">{task.description}</div>}
              </td>
              <td>{task.status.replace('_', ' ')}</td>
              <td>{task.priority}</td>
              <td>{task.assigned_to ?? 'Unassigned'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
