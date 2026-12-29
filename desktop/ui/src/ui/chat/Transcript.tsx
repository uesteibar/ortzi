// The conversation. Only what is near the screen is in the page, and the tail stays in sight
// while he is at the tail.
import { useVirtualizer } from '@tanstack/react-virtual';
import { useEffect, useLayoutEffect, useRef } from 'react';
import { useCore } from '../core';
import { Row } from './Row';
import { Status } from './Status';

const STATUS_KEY = 'status';
const ROW_GAP = 18;
const ROW_GUESS = 60;
/** This close to the end counts as being at the end. */
const TAIL_PX = 40;

export function Transcript() {
  const items = useCore((s) => s.conversation!.items);
  const status = useCore((s) => s.conversation!.status);
  const firstNewId = useCore((s) => s.conversation!.firstNewItemId);
  const scroller = useRef<HTMLDivElement>(null);
  const sizer = useRef<HTMLDivElement>(null);
  const atTail = useRef(true);
  const count = items.length + (status ? 1 : 0);

  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_GUESS,
    getItemKey: (i) => items[i]?.id ?? STATUS_KEY,
    // The library rounds heights to whole pixels, which moves the gaps off the mock's.
    measureElement: (node) => node.getBoundingClientRect().height,
    gap: ROW_GAP,
    overscan: 6,
  });

  // Rows that grow, rows that arrive and a foot that changes height all keep the tail in sight.
  useLayoutEffect(() => {
    const node = scroller.current!;
    const follow = () => {
      if (atTail.current) node.scrollTop = node.scrollHeight;
    };
    const sizes = new ResizeObserver(follow);
    sizes.observe(node);
    sizes.observe(sizer.current!);
    follow();
    return () => sizes.disconnect();
  }, []);

  // What he just sent comes into sight, wherever he was reading.
  const own = items.filter((i) => i.body.type === 'user').length;
  const before = useRef(own);
  useEffect(() => {
    if (own > before.current) {
      atTail.current = true;
      scroller.current!.scrollTop = scroller.current!.scrollHeight;
    }
    before.current = own;
  }, [own]);

  return (
    <div
      className="scroll"
      ref={scroller}
      onScroll={(e) => {
        const node = e.currentTarget;
        atTail.current = node.scrollHeight - node.scrollTop - node.clientHeight < TAIL_PX;
      }}
    >
      <div className="tr">
        <div className="sizer" ref={sizer} style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((row) => {
            const item = items[row.index];
            return (
              <div
                key={row.key}
                className="slot"
                data-index={row.index}
                ref={virtualizer.measureElement}
                style={{ transform: `translateY(${row.start}px)` }}
              >
                {item && item.id === firstNewId && (
                  <div className="newline" role="separator">
                    <span>New</span>
                  </div>
                )}
                {item ? <Row item={item} /> : status && <Status status={status} />}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
