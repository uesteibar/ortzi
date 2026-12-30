// The tasks that run behind the conversation: one quiet line on the composer's top edge.
import { Bot, ChevronRight, ChevronUp, SquareTerminal } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Task } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { elapsed } from '../format';
import { stops } from '../screen';
import { useEscape } from '../useEscape';
import { useNow } from '../useNow';

const KINDS: Record<Task['kind'], { name: string; Icon: typeof Bot; full: string }> = {
  process: { name: 'Terminal', Icon: SquareTerminal, full: 'command' },
  subagent: { name: 'Agent', Icon: Bot, full: 'goal' },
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

/** ↑ and ↓ move in the list, Enter and Space open and close the row, X stops it. */
function onTaskKey(event: React.KeyboardEvent<HTMLLIElement>, toggle: () => void, stop: () => void) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
  const row = event.currentTarget;
  // The keys of a control or of the open text are its own: there the arrows scroll.
  const own = event.target === row;
  if (own && (event.key === 'Enter' || event.key === ' ')) {
    if (!event.repeat) toggle();
  } else if (own && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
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
  const { name, Icon, full } = KINDS[task.kind];
  const [open, setOpen] = useState(false);
  const toggle = () => setOpen((was) => !was);
  const { out, why, stop } = useStop(task.id);
  const row = useRef<HTMLLIElement>(null);
  // Opened text comes into view. A row taller than the list starts at its line. It does not glide.
  useLayoutEffect(() => {
    if (open) row.current!.scrollIntoView({ block: 'nearest' });
  }, [open]);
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
      onKeyDown={(event) => onTaskKey(event, toggle, () => void (task.canStop && stop()))}
    >
      {/* Only this line opens and closes: a press in the text below is for selecting it. */}
      <div
        className="task-r"
        onClick={() => {
          row.current!.focus();
          toggle();
        }}
      >
        <span className="task-k" role="img" aria-label={name}>
          <Icon size={14} />
        </span>
        <span className="task-t cut" title={task.title}>
          {task.title}
        </span>
        <button
          type="button"
          className="task-open"
          tabIndex={-1}
          aria-expanded={open}
          aria-label={`${open ? 'Hide' : 'Show'} full ${full}`}
        >
          <ChevronRight size={13} />
        </button>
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
            onClick={(event) => {
              event.stopPropagation();
              // The button goes off: the row keeps the focus.
              row.current!.focus();
              void stop();
            }}
          >
            {out ? 'Stopping…' : 'Stop'}
          </button>
        )}
      </div>
      {open && (
        <>
          <div className={`task-full ${task.kind}`} role="group" aria-label={`Full ${full}`} tabIndex={0}>
            {task.detail}
          </div>
          {task.detailCut && <p className="task-note">The gateway sent only the start</p>}
        </>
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
