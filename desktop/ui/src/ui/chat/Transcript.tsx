// The conversation. Only what is near the screen is in the page, and the tail stays in sight
// while he is at the tail.
import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual';
import { ChevronDown } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useCore } from '../core';
import type { Item } from '../../core/types';
import { Row } from './Row';
import { shownNotes } from './sentNotes';
import { SentRow } from './SentRow';
import { Status } from './Status';
import { useSent } from './voice';

const STATUS_KEY = 'status';
const ROW_GAP = 18;
const ROW_GUESS = 60;
/** This close to the end counts as being at the end. */
const TAIL_PX = 40;
/** Enough rows to fill a tall window, however short each is. */
const TAIL_ROWS = 30;

/** Changes when something arrives at the end: a row, or more of a reply. */
const tailMark = (last: Item | undefined) =>
  last ? `${last.id}:${last.body.type === 'reply' ? last.body.markdown.length : ''}` : '';

export function Transcript() {
  const id = useCore((s) => s.conversation!.id);
  const items = useCore((s) => s.conversation!.items);
  const status = useCore((s) => s.conversation!.status);
  const firstNewId = useCore((s) => s.conversation!.firstNewItemId);
  /** His voice notes that are not messages yet: they stand where the messages will. */
  const waiting = shownNotes(useSent(id), items);
  const scroller = useRef<HTMLDivElement>(null);
  const sizer = useRef<HTMLDivElement>(null);
  const atTail = useRef(true);
  const lastTop = useRef(0);
  /** More than one view above the end. */
  const [far, setFar] = useState(false);
  const tail = tailMark(items.at(-1));
  const latest = useRef(tail);
  latest.current = tail;
  /** The end as it was when he was last there. */
  const seen = useRef(tail);
  const count = items.length + waiting.length + (status ? 1 : 0);
  const noteAt = (i: number) => waiting[i - items.length];

  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_GUESS,
    getItemKey: (i) => items[i]?.id ?? (noteAt(i) ? `note:${noteAt(i)!.id}` : STATUS_KEY),
    // The library rounds heights to whole pixels, which moves the gaps off the mock's.
    measureElement: (node) => node.getBoundingClientRect().height,
    gap: ROW_GAP,
    overscan: 6,
    // The library hears of a scroll late: at the tail, the last rows are drawn whatever it thinks.
    // Its first row being the top one then means it has not heard yet where an opened list stands.
    rangeExtractor: (range) => {
      const rows = atTail.current && range.startIndex === 0 ? [] : defaultRangeExtractor(range);
      if (!atTail.current) return rows;
      const from = Math.max((rows.at(-1) ?? -1) + 1, range.count - TAIL_ROWS);
      for (let i = from; i < range.count; i++) rows.push(i);
      return rows;
    },
  });
  // At the tail only `follow` moves the view: the library would move it from where it last saw it.
  virtualizer.shouldAdjustScrollPositionOnItemSizeChange = (row, _delta, list) =>
    !atTail.current && row.start < (list.scrollOffset ?? 0);

  /** Reads where he is. Only a move up takes him off the tail: what grows below him does not. */
  const look = () => {
    const node = scroller.current!;
    const distance = node.scrollHeight - node.scrollTop - node.clientHeight;
    if (distance < TAIL_PX) atTail.current = true;
    else if (node.scrollTop < lastTop.current) atTail.current = false;
    lastTop.current = node.scrollTop;
    if (atTail.current) seen.current = latest.current;
    setFar(!atTail.current && distance > node.clientHeight);
  };
  const follow = () => {
    look();
    const node = scroller.current!;
    if (!atTail.current) return;
    node.scrollTop = node.scrollHeight;
    lastTop.current = node.scrollTop;
  };
  const toEnd = () => {
    atTail.current = true;
    lastTop.current = 0;
    follow();
  };

  // What he just sent comes into sight, wherever he was reading.
  const own = items.filter((i) => i.body.type === 'user').length + waiting.length;
  const before = useRef(own);
  useLayoutEffect(() => {
    if (own > before.current) toEnd();
    before.current = own;
  }, [own]);

  // Every change is measured and keeps the tail in sight, before it is painted. A height kept from
  // before a row changed puts rows over each other, and the report of a new size comes late, or
  // never to a window that is hidden.
  useLayoutEffect(() => {
    for (const node of sizer.current!.children) {
      // Not `measureElement`: it reads nothing while a scroll goes on, as when a reply streams.
      const index = virtualizer.indexFromElement(node as HTMLDivElement);
      virtualizer.resizeItem(index, node.getBoundingClientRect().height);
    }
    follow();
  });

  // So does what changes without one: a row that grows by itself, a foot that changes height.
  const followNow = useRef(follow);
  useEffect(() => {
    followNow.current = follow;
  });
  useLayoutEffect(() => {
    const sizes = new ResizeObserver(() => followNow.current());
    sizes.observe(scroller.current!);
    sizes.observe(sizer.current!);
    return () => sizes.disconnect();
  }, []);

  return (
    <div className="scroll" ref={scroller} onScroll={look}>
      <div className="tr">
        <div className="sizer" ref={sizer} style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((row) => {
            const item = items[row.index];
            const note = noteAt(row.index);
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
                {item ? (
                  <Row item={item} />
                ) : note ? (
                  <SentRow note={note} textKey={id} conversationId={id} />
                ) : (
                  status && <Status status={status} />
                )}
              </div>
            );
          })}
        </div>
        {far && (
          <div className="down">
            <button
              type="button"
              onClick={toEnd}
              aria-label={
                seen.current === tail ? 'Go to bottom' : 'Go to bottom, new messages below'
              }
            >
              <ChevronDown size={16} />
              {seen.current !== tail && <span className="down-dot" />}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
