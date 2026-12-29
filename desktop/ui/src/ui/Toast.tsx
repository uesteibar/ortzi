import { useEffect, useLayoutEffect, useRef } from 'react';
import { showToast, toast, undoArchive } from './archive';
import { useCoreStore } from './core';
import { chord } from './keys';

/** A column narrower than this is closed. */
const OPEN_PX = 100;
const GAP_PX = 8;

const columnBox = (name: 'bots' | 'sessions') =>
  document.querySelector(`[data-column="${name}"]`)?.getBoundingClientRect();

/** At the foot of the sessions column, where the row was. */
export function Toast() {
  const store = useCoreStore();
  const shown = toast.use();
  const element = useRef<HTMLDivElement>(null);

  // What the core refuses is said here, whatever the intent was.
  useEffect(() => store.onRefused((reason) => showToast({ label: reason })), [store]);

  useLayoutEffect(() => {
    const node = element.current;
    if (!node) return;
    const sessions = columnBox('sessions');
    const edge = sessions && sessions.width > OPEN_PX ? sessions.left : (columnBox('bots')?.right ?? 0);
    node.style.left = `${edge + GAP_PX}px`;
  }, [shown]);

  if (!shown) return null;
  return (
    <div className="toast" role="status" ref={element}>
      <span className={shown.title ? 'to-l' : 'to-t'}>{shown.label}</span>
      {shown.title && (
        <>
          <span className="to-t cut">{shown.title}</span>
          <button
            type="button"
            className="lnk"
            title={`Undo (${chord('Z')})`}
            onClick={() => undoArchive(store)}
          >
            Undo
          </button>
        </>
      )}
    </div>
  );
}
