// The tasks that run behind the conversation: one quiet line on the composer's top edge.
import { Bot, ChevronUp, SquareTerminal } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Task } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { elapsed } from '../format';
import { stops } from '../screen';
import { useEscape } from '../useEscape';
import { useNow } from '../useNow';

const KINDS: Record<Task['kind'], { name: string; Icon: typeof Bot }> = {
  process: { name: 'Terminal', Icon: SquareTerminal },
  subagent: { name: 'Agent', Icon: Bot },
};

/** The control of a task that the gateway can stop. */
function useStop(taskId: string) {
  const store = useCoreStore();
  const conversationId = useCore((s) => s.conversation!.id);
  const key = `${conversationId}|${taskId}`;
  const why = stops.use()[key];
  const out = why === null;
  return {
    out,
    why,
    /** The task then leaves through the core, when it has ended. */
    async stop() {
      if (stops.get()[key] === null) return;
      stops.set({ ...stops.get(), [key]: null });
      const answer = await store.attempt({
        method: 'stopTask',
        params: { conversationId, taskId },
      });
      if ('reason' in answer) stops.set({ ...stops.get(), [key]: answer.reason });
    },
  };
}

/** ↑ and ↓ move in the list, X stops the row. */
function onTaskKey(event: React.KeyboardEvent<HTMLLIElement>, stop: () => void) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
  const row = event.currentTarget;
  if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
    const next = event.key === 'ArrowUp' ? row.previousElementSibling : row.nextElementSibling;
    (next as HTMLElement | null)?.focus();
  } else if (event.key.toLowerCase() === 'x') {
    if (!event.repeat) stop();
  } else return;
  // Here X is not "deny".
  event.preventDefault();
  event.stopPropagation();
}

function TaskItem({ task }: { task: Task }) {
  const time = useNow((now) => elapsed(task.startedMs, now));
  const { name, Icon } = KINDS[task.kind];
  const { out, why, stop } = useStop(task.id);
  const row = useRef<HTMLLIElement>(null);
  // The focus of a task that ends goes to the row beside it.
  useLayoutEffect(() => {
    const own = row.current!;
    return () => {
      if (!own.contains(document.activeElement)) return;
      const next = own.nextElementSibling ?? own.previousElementSibling;
      (next as HTMLElement | null)?.focus();
    };
  }, []);
  return (
    <li
      className="task"
      data-task={task.id}
      tabIndex={-1}
      ref={row}
      onKeyDown={(event) => onTaskKey(event, () => void (task.canStop && stop()))}
    >
      <span className="task-k" role="img" aria-label={name}>
        <Icon size={14} />
      </span>
      <span className="task-t cut" title={task.title}>
        {task.title}
      </span>
      {why && (
        <span className="task-why cut" role="status" title={why}>
          {why}
        </span>
      )}
      <span className="task-el">{time}</span>
      {task.canStop && (
        <button
          type="button"
          className="task-stop"
          disabled={out}
          onClick={() => {
            // The button goes off: the row keeps the focus.
            row.current!.focus();
            void stop();
          }}
        >
          {out ? 'Stopping…' : 'Stop'}
        </button>
      )}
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
