// A button of the bots column that opens a panel beside it. It opens on hover, and stays open after a
// click. One panel of the rail is open at a time.
import { type ReactNode, useCallback, useEffect, useRef } from 'react';
import { usePrefs } from '../prefs';
import { value } from '../screen';
import { useEscape } from '../useEscape';
import { beside } from './beside';

/** Time to move from the button into the panel. */
const HIDE_MS = 220;
const EDGE_PX = 8;

interface Open {
  title: string;
  /** A click, or the menu of a row, holds the panel open without the pointer. */
  held: boolean;
}

const opened = value<Open | null>(null);

interface Props {
  title: string;
  /** The name of the button. */
  label: string;
  /** What the button shows. */
  icon: ReactNode;
  children(close: () => void): ReactNode;
}

export function RailPanel({ title, label, icon, children }: Props) {
  const now = opened.use();
  const how = now?.title !== title ? null : now.held ? 'held' : 'hover';
  const button = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const timer = useRef<number>(undefined);
  const fromKeyboard = useRef(false);

  // Passed to the rows during render, so it touches no ref. A late timer finds nothing to close.
  const close = useCallback(() => {
    if (opened.get()?.title === title) opened.set(null);
  }, [title]);
  // The button goes with its last row, and takes its panel with it. A panel also does not stay
  // behind when the sidebar changes its side.
  const side = usePrefs((p) => p.side);
  useEffect(
    () => () => {
      clearTimeout(timer.current);
      close();
    },
    [close, side],
  );

  useEscape(how !== null, () => {
    const inside = panel.current?.contains(document.activeElement);
    close();
    if (inside) button.current?.focus();
  });

  useEffect(() => {
    const node = panel.current;
    const anchor = button.current?.getBoundingClientRect();
    if (!how || !node || !anchor) return;
    const lowest = window.innerHeight - node.offsetHeight - EDGE_PX;
    beside(node, anchor);
    node.style.top = `${Math.max(EDGE_PX, Math.min(anchor.top - 6, lowest))}px`;
    if (fromKeyboard.current) node.querySelector<HTMLElement>('[data-row]')?.focus();
    fromKeyboard.current = false;
  }, [how]);

  useEffect(() => {
    if (!how) return;
    const outside = (event: PointerEvent) => {
      const at = event.target as Element;
      // The menu of a row is drawn outside the panel.
      if (at.closest('[role="menu"]')) return;
      if (!panel.current?.contains(at) && !button.current?.contains(at)) close();
    };
    window.addEventListener('pointerdown', outside);
    window.addEventListener('resize', close);
    return () => {
      window.removeEventListener('pointerdown', outside);
      window.removeEventListener('resize', close);
    };
  }, [how, close]);

  const enter = () => {
    clearTimeout(timer.current);
    if (!opened.get()?.held) opened.set({ title, held: false });
  };
  const leave = () => {
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      if (!opened.get()?.held) close();
    }, HIDE_MS);
  };

  return (
    <>
      <button
        type="button"
        className="railbtn"
        ref={button}
        aria-haspopup="dialog"
        aria-expanded={how === 'held'}
        aria-label={label}
        onPointerEnter={enter}
        onPointerLeave={leave}
        onClick={(e) => {
          fromKeyboard.current = e.detail === 0;
          clearTimeout(timer.current);
          opened.set(how === 'held' ? null : { title, held: true });
        }}
      >
        {icon}
      </button>
      {how && (
        <div
          className="npanel"
          ref={panel}
          role="dialog"
          aria-label={title}
          onPointerEnter={enter}
          onPointerLeave={leave}
          onContextMenu={() => opened.set({ title, held: true })}
        >
          <div className="sec-h">{title}</div>
          {children(close)}
        </div>
      )}
    </>
  );
}
