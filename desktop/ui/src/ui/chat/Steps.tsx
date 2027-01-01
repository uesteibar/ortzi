// What a turn does now, and what it did: one line, and every step of the turn over it, one press
// away. The status line of a running turn and the line that stays after the answer are the same.
import { ChevronRight, X } from 'lucide-react';
import { memo, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import type { Item, StatusLine, Step } from '../../core/types';
import { elapsed } from '../format';
import { Mark } from '../Mark';
import { useNow } from '../useNow';
import { Fold } from '../Fold';
import { whileFolds } from '../motion';

/** How long the steps take to open or close: `--t3`, and a frame. */
export const UNFOLD_MS = 340;
/** A step that took less says no time. */
const SHORT_MS = 1000;
/** This close to its end the list counts as being there. */
const END_PX = 8;

/** Opens the first of `ids`, or closes all of them. What he pressed stays where it is. */
export type Press = (at: HTMLElement, ids: readonly string[]) => void;

/** The whole text of a step is open under a name of its own: the id of a step opens its list. */
const textOf = (step: Step) => `text:${step.id}`;

/** Where he scrolled a list to, by its first step. At its end a list is not in here. */
const places = new Map<string, number>();
/** A step of the line that left with the focus in it: the line that stays takes the focus. */
let left: string | undefined;

/**
 * The line of a turn that is over comes a moment before its status line goes. `startedMs` tells
 * two turns apart whose model numbers its calls anew.
 */
export function staysIn(items: readonly Item[], status: StatusLine): boolean {
  const last = items.findLast((item) => item.body.type === 'worked')?.body;
  const [first] = status.steps;
  if (last?.type !== 'worked' || !first) return false;
  return last.steps.some((step) => step.id === first.id && step.startedMs === first.startedMs);
}

function took(from: number | null, to: number): string {
  return from === null || to - from < SHORT_MS ? '' : elapsed(from, to);
}

/** The time of a step that runs counts by itself. */
function Runs({ from }: { from: number | null }) {
  return useNow((now) => took(from, now));
}

interface RowProps {
  step: Step;
  open: boolean;
  press: Press;
}

const StepRow = memo(function StepRow({ step, open, press }: RowProps) {
  const { line, command, text, textCut, startedMs, endedMs, failed } = step;
  const time = endedMs === null ? null : took(startedMs, endedMs);
  const full = useRef<HTMLDivElement>(null);
  // Opened text comes into the view of the list.
  useLayoutEffect(() => {
    const block = full.current;
    if (!open || !block) return;
    const list = block.closest('.steps-in')!;
    // With the fold as it opens: the list has no room to scroll to before.
    return whileFolds(block, () => {
      const below = block.getBoundingClientRect().bottom - list.getBoundingClientRect().bottom;
      if (below > 0) list.scrollTop += below;
    });
  }, [open]);
  // Not the time that counts, as in the line.
  const spoken = [line, failed && 'failed', time === null ? 'running' : time];
  return (
    <div>
      <button
        type="button"
        className="step"
        aria-expanded={open}
        aria-label={spoken.filter(Boolean).join(', ')}
        onClick={(event) => press(event.currentTarget, [textOf(step)])}
      >
        <i>{failed && <X size={13} />}</i>
        <span className={command ? 'step-w cmd' : 'step-w'}>{line}</span>
        <span className="step-t">{time ?? <Runs from={startedMs} />}</span>
      </button>
      <Fold open={open} ref={full}>
        <div className="step-f" role="group" aria-label="Whole text" tabIndex={0}>
          {text ?? line}
        </div>
        {textCut && <p className="step-note">Only the start is shown</p>}
      </Fold>
    </div>
  );
});

interface ListProps {
  steps: Step[];
  opened: ReadonlySet<string>;
  press: Press;
}

function StepList({ steps, opened, press }: ListProps) {
  const list = useRef<HTMLDivElement>(null);
  const first = steps[0]!.id;
  const atEnd = useRef(!places.has(first));
  const shown = useRef(0);
  const look = () => {
    const { scrollTop, scrollHeight, clientHeight } = list.current!;
    atEnd.current = scrollHeight - scrollTop - clientHeight < END_PX;
    if (atEnd.current) places.delete(first);
    else places.set(first, scrollTop);
  };
  // It starts at its end, or where he left it, and follows what comes while he is at the end.
  useLayoutEffect(() => {
    const node = list.current!;
    if (steps.length !== shown.current) {
      if (atEnd.current) node.scrollTop = node.scrollHeight;
      else if (!shown.current) node.scrollTop = places.get(first)!;
    }
    shown.current = steps.length;
    look();
  });
  return (
    <div className="steps-in" ref={list} onScroll={look}>
      {steps.map((step) => (
        <StepRow key={step.id} step={step} open={opened.has(textOf(step))} press={press} />
      ))}
    </div>
  );
}

interface Props extends ListProps {
  className: string;
  children: (open: boolean) => ReactNode;
}

function Steps({ steps, opened, press, className, children }: Props) {
  // An older page puts more steps before these, and the answer moves them to another line: one of
  // them in what he opened is enough.
  const open = steps.some((step) => opened.has(step.id));
  const [there, setThere] = useState(open);
  if (open && !there) setThere(true);
  useEffect(() => {
    if (open) return;
    const closed = setTimeout(() => setThere(false), UNFOLD_MS);
    return () => clearTimeout(closed);
  }, [open]);
  /** What the view holds over the line when he presses it: the list goes no higher. */
  const [room, setRoom] = useState<number>();
  const block = useRef<HTMLDivElement>(null);
  const head = useRef<HTMLButtonElement>(null);
  const last = useRef<string>(undefined);
  useLayoutEffect(() => {
    last.current = steps.at(-1)?.id;
    if (!left || !steps.some((step) => step.id === left)) return;
    left = undefined;
    if (document.activeElement === document.body) head.current!.focus({ preventScroll: true });
  }, [steps]);
  useLayoutEffect(() => {
    const own = block.current!;
    return () => {
      if (own.contains(document.activeElement)) left = last.current;
    };
  }, []);

  return (
    <div className="steps" ref={block} style={{ '--room': room && `${room}px` } as React.CSSProperties}>
      <div className="steps-l" data-open={open} inert={!open}>
        <div>{there && <StepList steps={steps} opened={opened} press={press} />}</div>
      </div>
      {steps.length ? (
        <button
          type="button"
          className={className}
          ref={head}
          aria-expanded={open}
          onClick={(event) => {
            const at = event.currentTarget;
            const view = at.closest('.scroll')!;
            if (!open) setRoom(at.getBoundingClientRect().top - view.getBoundingClientRect().top);
            places.delete(steps[0]!.id);
            press(at, steps.map((step) => step.id));
          }}
        >
          {children(open)}
          <ChevronRight size={13} />
        </button>
      ) : (
        <div className={className}>{children(false)}</div>
      )}
    </div>
  );
}

interface StatusProps {
  status: StatusLine;
  opened: ReadonlySet<string>;
  press: Press;
}

/** The one status line of a running turn. */
export const Status = memo(function Status({ status, opened, press }: StatusProps) {
  const { text, command, openText, startedAtMs, steps } = status;
  const time = useNow((now) => elapsed(startedAtMs, now));
  return (
    <Steps steps={steps} opened={opened} press={press} className="status">
      {(open) => (
        <>
          <span className="status-s" aria-hidden="true">
            <Mark mark="working" />
          </span>
          <span
            key={open ? openText : text}
            className={command && !open ? 'step-w cmd' : 'step-w'}
          >
            {open ? openText : text}
          </span>
          {/* A time that counts would be read again and again. */}
          <span className="el" aria-hidden="true">
            {time}
          </span>
        </>
      )}
    </Steps>
  );
});

interface WorkedProps {
  body: Extract<Item['body'], { type: 'worked' }>;
  opened: ReadonlySet<string>;
  press: Press;
}

/** The line that stays after the answer. */
export function Worked({ body, opened, press }: WorkedProps) {
  return (
    <Steps steps={body.steps} opened={opened} press={press} className="steps-h">
      {() => body.line}
    </Steps>
  );
}
