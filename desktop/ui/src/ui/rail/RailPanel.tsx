// A button of the bots column that opens a panel beside it. It opens on hover, and stays open after a
// click. One panel of the rail is open at a time.
import { type ReactNode, useCallback, useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
import { DROPS, useLeave } from '../motion';
import { usePrefs } from '../prefs';
import { railPanel as opened } from '../screen';
import { useEscape } from '../useEscape';
import { beside } from './beside';

/** Time to move from the button into the panel. */
const HIDE_MS = 220;
const EDGE_PX = 8;

interface Props {
  title: string;
  /** The name of the button. */
  label: string;
  /** What the button shows. None: no button, and only something else opens the panel. */
  icon: ReactNode;
  /**
   * The button is in the foot. Its panel has its own heading, stands beside the whole column and
   * grows up from the edge of the window.
   */
  foot?: boolean;
  children(close: () => void): ReactNode;
}

export function RailPanel({ title, label, icon, foot, children }: Props) {
  const now = opened.use();
  const how = now?.title !== title ? null : now.held ? 'held' : 'hover';
  const button = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const leaves = useLeave(DROPS, () => true, panel);
  const timer = useRef<number>(undefined);
  const fromKeyboard = useRef(false);

  // Passed to the rows during render, so it touches no ref. A late timer finds nothing to close.
  const close = useCallback(() => {
    if (opened.get()?.title === title) opened.set(null);
  }, [title]);
  // The button goes with its last row, and takes its panel with it. A panel also does not stay
  // behind when the sidebar changes its side or its width.
  const side = usePrefs((p) => p.side);
  const bots = usePrefs((p) => p.bots);
  useEffect(
    () => () => {
      clearTimeout(timer.current);
      close();
    },
    [close, side, bots],
  );

  useEscape(how !== null, () => {
    const inside = panel.current?.contains(document.activeElement);
    close();
    if (inside) button.current?.focus();
  });

  useEffect(() => {
    const node = panel.current;
    const from = foot ? document.querySelector('.col1') : button.current;
    const anchor = from?.getBoundingClientRect();
    if (!how || !node || !anchor) return;
    beside(node, anchor);
    if (!foot) {
      const lowest = window.innerHeight - node.offsetHeight - EDGE_PX;
      node.style.top = `${Math.max(EDGE_PX, Math.min(anchor.top - 6, lowest))}px`;
    }
    // From the finder the focus is still in the chat, whose field would take the Esc.
    const elsewhere = foot && how === 'held' && document.activeElement !== button.current;
    // The keys scroll a panel without rows.
    if (fromKeyboard.current || elsewhere) {
      (node.querySelector<HTMLElement>('[data-row]') ?? node).focus();
    }
    fromKeyboard.current = false;
  }, [how, foot]);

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

  const drawn = how && (
    <div
      className={foot ? `npanel npanel-foot side-${side}` : 'npanel'}
      ref={leaves}
      role="dialog"
      aria-label={title}
      tabIndex={-1}
      onPointerEnter={enter}
      onPointerLeave={leave}
      onContextMenu={() => opened.set({ title, held: true })}
    >
      {!foot && <div className="sec-h">{title}</div>}
      {children(close)}
    </div>
  );
  return (
    <>
      {icon && (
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
      )}
      {/* The foot is a layer of its own, under what the other columns draw over themselves. */}
      {foot ? createPortal(drawn, document.body) : drawn}
    </>
  );
}
