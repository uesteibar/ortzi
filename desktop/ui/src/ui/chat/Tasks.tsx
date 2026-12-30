// The tasks that run behind the conversation: one quiet line on the composer's top edge.
import { Bot, ChevronUp, SquareTerminal } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { Task } from '../../core/types';
import { useCore } from '../core';
import { elapsed } from '../format';
import { useEscape } from '../useEscape';
import { useNow } from '../useNow';

const KINDS: Record<Task['kind'], { name: string; Icon: typeof Bot }> = {
  process: { name: 'Terminal', Icon: SquareTerminal },
  subagent: { name: 'Agent', Icon: Bot },
};

function TaskItem({ task }: { task: Task }) {
  const time = useNow((now) => elapsed(task.startedMs, now));
  const { name, Icon } = KINDS[task.kind];
  return (
    <li className="task" data-task={task.id} tabIndex={-1}>
      <span className="task-k" role="img" aria-label={name}>
        <Icon size={14} />
      </span>
      <span className="task-t cut" title={task.title}>
        {task.title}
      </span>
      <span className="task-el">{time}</span>
    </li>
  );
}

function TaskLine({ tasks }: { tasks: readonly Task[] }) {
  const [open, setOpen] = useState(false);
  const list = useRef<HTMLUListElement>(null);
  useEscape(open, () => setOpen(false));
  // The open list has the focus. What had it gets it back when the list goes with it.
  useEffect(() => {
    if (!open) return;
    const before = document.activeElement;
    list.current!.querySelector<HTMLElement>('[data-task]')?.focus();
    return () => {
      if (document.activeElement === document.body && before instanceof HTMLElement) before.focus();
    };
  }, [open]);
  return (
    <div className="tasks">
      {open && (
        <ul className="task-list" aria-label="Running tasks" ref={list}>
          {tasks.map((task) => (
            <TaskItem key={task.id} task={task} />
          ))}
        </ul>
      )}
      <button type="button" className="task-line" data-act="tasks" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className="mk mk-work" aria-hidden="true" />
        {tasks.length === 1 ? '1 task running' : `${tasks.length} tasks running`}
        <ChevronUp size={13} />
      </button>
    </div>
  );
}

/** Gone with the last task, so that the next one starts closed again. */
export function Tasks() {
  const tasks = useCore((s) => s.conversation!.tasks);
  return tasks.length ? <TaskLine tasks={tasks} /> : null;
}
