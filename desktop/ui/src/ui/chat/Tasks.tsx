// The tasks that run behind the conversation: one quiet control at the end of the chat header.
import { Bot, ChevronDown, ChevronRight, SquareTerminal } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { Task } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { elapsed } from '../format';
import { Mark } from '../Mark';
import { DROPS, useLeave, whileFolds } from '../motion';
import { stops } from '../screen';
import { useEscape } from '../useEscape';
import { useNow } from '../useNow';
import { Fold } from '../Fold';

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
    const own = row.current!;
    if (open) return whileFolds(own, () => own.scrollIntoView({ block: 'nearest' }));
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
      <Fold open={open}>
        <div className={`task-full ${task.kind}`} role="group" aria-label={`Full ${full}`} tabIndex={0}>
          {task.detail}
        </div>
        {task.detailCut && <p className="task-note">The gateway sent only the start</p>}
      </Fold>
    </li>
  );
}

/** True when a Tab from `at` would take the focus out of the popover. */
function leaves(popover: HTMLElement, at: Element | null, back: boolean) {
  const stops = [...popover.querySelectorAll<HTMLElement>('button:enabled, [tabindex="0"]')].filter(
    (stop) => stop.tabIndex >= 0,
  );
  const side = back ? Node.DOCUMENT_POSITION_PRECEDING : Node.DOCUMENT_POSITION_FOLLOWING;
  return !at || !stops.some((stop) => stop !== at && at.compareDocumentPosition(stop) & side);
}

/** The list, in a popover under its control, right end on right end. It is not in the header, which
    drags the window on the Mac. */
function TaskPopover({
  anchor,
  tasks,
  onClose,
}: {
  anchor: HTMLElement;
  tasks: readonly Task[];
  onClose(): void;
}) {
  const popover = useRef<HTMLDivElement>(null);
  const leaving = useLeave(DROPS, () => true, popover);
  useEscape(true, onClose);
  useLayoutEffect(() => {
    const node = popover.current!;
    const at = anchor.getBoundingClientRect();
    node.style.top = `${at.bottom + 6}px`;
    node.style.right = `${window.innerWidth - at.right}px`;
  });
  // The open list has the focus. What had it gets it back when the list goes.
  useEffect(() => {
    const before = document.activeElement;
    popover.current!.querySelector<HTMLElement>('[data-task]')?.focus();
    return () => {
      if (document.activeElement === document.body && before instanceof HTMLElement) before.focus();
    };
  }, []);
  return createPortal(
    <>
      <div className="scrim" onClick={onClose} />
      <div
        className="pop"
        data-kind="tasks"
        ref={leaving}
        role="dialog"
        aria-label="Running tasks"
        onKeyDown={(event) => {
          // Nothing behind the popover takes the focus.
          if (event.key !== 'Tab' || !leaves(popover.current!, document.activeElement, event.shiftKey)) return;
          event.preventDefault();
          onClose();
        }}
      >
        <ul className="task-list" aria-label="Running tasks">
          {tasks.map((task) => (
            <TaskItem key={task.id} task={task} />
          ))}
        </ul>
      </div>
    </>,
    document.body,
  );
}

function TaskControl({ tasks }: { tasks: readonly Task[] }) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  return (
    <>
      <button
        type="button"
        className="tasksbtn"
        data-act="tasks"
        aria-haspopup="dialog"
        aria-expanded={anchor !== null}
        onClick={(event) => setAnchor(anchor ? null : event.currentTarget)}
      >
        <span aria-hidden="true">
          <Mark mark="working" />
        </span>
        {tasks.length === 1 ? '1 task running' : `${tasks.length} tasks running`}
        <ChevronDown size={13} />
      </button>
      {anchor && <TaskPopover anchor={anchor} tasks={tasks} onClose={() => setAnchor(null)} />}
    </>
  );
}

/** Gone with the last task, so that the next one starts closed again. */
export function Tasks() {
  const tasks = useCore((s) => s.conversation!.tasks);
  return tasks.length ? <TaskControl tasks={tasks} /> : null;
}
