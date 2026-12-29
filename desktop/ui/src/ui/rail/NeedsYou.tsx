// What waits for an answer. A count on the rail that opens a panel; rows in list mode.
import { memo, useCallback, useEffect, useRef, useState } from 'react';
import type { NeedsYouRow } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { Face } from '../Face';
import { since } from '../format';
import { Mark } from '../Mark';
import { useEscape } from '../useEscape';
import { useNow } from '../useNow';

/** Time to move from the button into the panel. */
const HIDE_MS = 220;

const NeedRow = memo(function NeedRow({ row, onOpen }: { row: NeedsYouRow; onOpen?: () => void }) {
  const store = useCoreStore();
  const waiting = useNow((now) => since(row.sinceMs, now));
  return (
    <button
      type="button"
      className="navrow nrow"
      data-row=""
      onClick={() => {
        onOpen?.();
        store.open(row.conversationId);
      }}
    >
      <Face face={row.face} size={22} />
      <span className="nx">
        <span className="nt">{row.asked}</span>
        <span className="nm cut">
          {row.place} · {waiting}
        </span>
      </span>
      <Mark mark="needsYou" />
    </button>
  );
});

/** Opens on hover, and stays open after a click. */
function NeedsButton({ rows }: { rows: NeedsYouRow[] }) {
  const [open, setOpen] = useState<'hover' | 'pinned' | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const timer = useRef<number>(undefined);
  const fromKeyboard = useRef(false);

  const close = useCallback(() => {
    clearTimeout(timer.current);
    setOpen(null);
  }, []);

  useEscape(open !== null, () => {
    const inside = panel.current?.contains(document.activeElement);
    close();
    if (inside) button.current?.focus();
  });

  useEffect(() => () => clearTimeout(timer.current), []);

  useEffect(() => {
    const node = panel.current;
    const anchor = button.current?.getBoundingClientRect();
    if (!open || !node || !anchor) return;
    node.style.left = `${anchor.right + 12}px`;
    node.style.top = `${Math.max(8, anchor.top - 6)}px`;
    if (fromKeyboard.current) node.querySelector<HTMLElement>('[data-row]')?.focus();
    fromKeyboard.current = false;
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      const at = event.target as Node;
      if (!panel.current?.contains(at) && !button.current?.contains(at)) close();
    };
    window.addEventListener('pointerdown', outside);
    window.addEventListener('resize', close);
    return () => {
      window.removeEventListener('pointerdown', outside);
      window.removeEventListener('resize', close);
    };
  }, [open, close]);

  const enter = () => {
    clearTimeout(timer.current);
    setOpen((o) => o ?? 'hover');
  };
  const leave = () => {
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setOpen((o) => (o === 'hover' ? null : o)), HIDE_MS);
  };

  return (
    <>
      <button
        type="button"
        className="needbtn"
        ref={button}
        aria-haspopup="dialog"
        aria-expanded={open === 'pinned'}
        aria-label={`Needs you: ${rows.length}`}
        onPointerEnter={enter}
        onPointerLeave={leave}
        onClick={(e) => {
          fromKeyboard.current = e.detail === 0;
          clearTimeout(timer.current);
          setOpen(open === 'pinned' ? null : 'pinned');
        }}
      >
        <span>{rows.length}</span>
      </button>
      {open && (
        <div
          className="npanel"
          ref={panel}
          role="dialog"
          aria-label="Needs you"
          onPointerEnter={enter}
          onPointerLeave={leave}
        >
          <div className="sec-h">Needs you</div>
          {rows.map((row) => (
            <NeedRow key={row.conversationId} row={row} onOpen={close} />
          ))}
        </div>
      )}
    </>
  );
}

export function NeedsYou({ rail }: { rail: boolean }) {
  const rows = useCore((s) => s.roster?.needsYou);
  if (!rows?.length) return null;
  if (rail) return <NeedsButton rows={rows} />;
  return (
    <section className="sec" aria-label="Needs you">
      <h2 className="sec-h">Needs you</h2>
      {rows.map((row) => (
        <NeedRow key={row.conversationId} row={row} />
      ))}
    </section>
  );
}
