// The one status line of a running turn, and the steps behind it.
import { memo, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { StatusLine, Step } from '../../core/types';
import { clock, elapsed } from '../format';
import { Mark } from '../Mark';
import { useEscape } from '../useEscape';
import { useNow } from '../useNow';

const HEADER_PX = 56;

function Steps({ steps, anchor, onClose }: { steps: Step[]; anchor: HTMLElement; onClose(): void }) {
  const element = useRef<HTMLDivElement>(null);
  useEscape(true, onClose);

  // Above the line when there is room, else below it.
  useLayoutEffect(() => {
    const node = element.current!;
    const at = anchor.getBoundingClientRect();
    const above = at.top - node.offsetHeight - 8 > HEADER_PX;
    node.style.left = `${Math.max(12, Math.min(at.left, window.innerWidth - node.offsetWidth - 12))}px`;
    node.style.top = above ? '' : `${at.bottom + 6}px`;
    node.style.bottom = above ? `${window.innerHeight - at.top + 6}px` : '';
    node.style.transformOrigin = above ? '0 100%' : '0 0';
  });

  return createPortal(
    <>
      <div className="scrim" onClick={onClose} />
      <div className="pop" ref={element} role="dialog" aria-label="Steps in this turn">
        <div className="pop-h">Steps in this turn</div>
        <ol className="steps">
          {steps.map((step, i) => {
            const current = i === steps.length - 1;
            return (
              <li key={i} className={current ? 'cur' : undefined}>
                <time>{clock(step.atMs)}</time>
                <span>{step.text}</span>
                {current && <Mark mark="working" />}
              </li>
            );
          })}
        </ol>
      </div>
    </>,
    document.body,
  );
}

export const Status = memo(function Status({ status }: { status: StatusLine }) {
  /** The line itself, while its steps are open. */
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const time = useNow((now) => elapsed(status.startedAtMs, now));
  return (
    <>
      <button
        type="button"
        className="status"
        aria-haspopup="dialog"
        aria-expanded={anchor !== null}
        title="Show the steps of this turn"
        onClick={(e) => setAnchor(anchor ? null : e.currentTarget)}
      >
        <Mark mark="working" />
        <span>{status.text}</span>
        <span className="el">{time}</span>
      </button>
      {anchor && <Steps steps={status.steps} anchor={anchor} onClose={() => setAnchor(null)} />}
    </>
  );
});
