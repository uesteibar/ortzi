// The conversation. Only what is near the screen is in the page, the tail stays in sight while he
// is at the tail, and rows that come above the ones he reads do not move them.
import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual';
import { ChevronDown } from 'lucide-react';
import {
  type Key,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from 'react';
import { flushSync } from 'react-dom';
import { useCore, useCoreStore } from '../core';
import { usePrefs } from '../prefs';
import { textSize } from '../textSize';
import type { Item, StatusLine } from '../../core/types';
import { reducedMotion } from '../motion';
import { Day } from './Day';
import { find } from './find';
import { linesOf, messageLines } from './lines';
import { createMarks } from './marks';
import { comeIn, goOn, goOut, sized } from './moves';
import { Grown } from './Parts';
import { ReplyNews } from './ReplyNews';
import { Row } from './Row';
import { shownNotes } from './sentNotes';
import { useSent } from './sent';
import { SentRow } from './SentRow';
import { type Press, Status, staysIn, UNFOLD_MS } from './Steps';
import { placeTimes } from './timePlace';
import { SubagentNews, toggled } from './Subagents';

const ROW_GAP = 18;
const ROW_GUESS = 60;
const DAY_GUESS = 26;
/** This close to the end counts as being at the end. */
const TAIL_PX = 40;
/** Enough rows to fill a tall window, however short each is. */
const TAIL_ROWS = 30;
/** How long the steps that he pressed are held in place: they open in less, but a frame can be late. */
const HOLD_MS = 1000;
const SCROLL_KEY = /^(Page|Arrow|Home|End)/;
/** Older rows are asked for when this many views, or fewer, are above the one on screen. */
const OLDER_SCREENS = 2;

/** A match that he goes to stands at least this far from the edges of the view and from the bar. */
const SIGHT_PX = 8;
/** How often the view is moved for one match: a few times, as the heights on the way are guesses. */
const MOST_TRIES = 12;

/** Scrolls what the words are in sideways, such as a block of code, until they are in sight. */
function showAcross(words: Range, within: Element) {
  let node = words.startContainer.parentElement;
  for (; node && node !== within; node = node.parentElement) {
    if (node.scrollWidth <= node.clientWidth) continue;
    const [box, view] = [words.getBoundingClientRect(), node.getBoundingClientRect()];
    if (box.left >= view.left && box.right <= view.right) continue;
    node.scrollLeft += box.left - view.left - (view.width - box.width) / 2;
  }
}

/** The part of a reply that stands at `top`, when the reply itself begins above it. */
function partAt(slot: Element, top: number): Element | undefined {
  for (const parts of slot.querySelectorAll('.parts')) {
    const { top: from, bottom } = parts.getBoundingClientRect();
    if (from >= top || bottom <= top) continue;
    return [...parts.children].find((part) => part.getBoundingClientRect().bottom > top);
  }
}

const placeIn = (slot: Element, part: Element) =>
  part.getBoundingClientRect().top - slot.getBoundingClientRect().top;

/** Changes when something arrives at the end: a row, or more of a reply. */
const tailMark = (last: Item | undefined) =>
  last ? `${last.id}:${last.body.type === 'reply' ? last.body.markdown.length : ''}` : '';

export function Transcript() {
  const id = useCore((s) => s.conversation!.id);
  const items = useCore((s) => s.conversation!.items);
  const status = useCore((s) => s.conversation!.status);
  const firstNewId = useCore((s) => s.conversation!.firstNewItemId);
  const hasOlder = useCore((s) => s.conversation!.hasOlder);
  const link = useCore((s) => s.roster?.connection?.state ?? 'online');
  /** In the first moments after a loss the core keeps what is asked for until it is back. */
  const online = link === 'online' || link === 'returning';
  const store = useCoreStore();
  /** What he sent that is no message yet: it stands where the message will. */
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
  const messages = useMemo(() => messageLines(items), [items]);
  const works = status !== null && !staysIn(items, status);
  /** The status line of a turn that ended at the tail, while it goes. */
  const [left, setLeft] = useState<StatusLine | null>(null);
  const drawn = works ? status : null;
  const [shownStatus, setShownStatus] = useState(drawn);
  if (shownStatus !== drawn) {
    setShownStatus(drawn);
    // Its steps go to the "Worked" line first, then the line goes.
    const ends = drawn === null && shownStatus !== null;
    setLeft(ends && atTail.current && !reducedMotion() ? shownStatus : null);
  }
  const lines = linesOf(messages, waiting, works, Date.now(), left !== null);
  const count = lines.length;
  /** Not yet put where he reads from: the end, or the first reply that he has not seen. */
  const opening = useRef(true);
  /** The rows of the last paint that reached into the view or below it, with where each stood. */
  const stood = useRef<{ key: unknown; index: number; start: number; size: number }[]>([]);
  /** Where the view stood then. */
  const stoodTop = useRef(0);
  const size = usePrefs(textSize);
  /** What he read then, when its row began above the view: a part of it, and its place in it. */
  const reading = useRef<{ key: unknown; part: Element; at: number }>(undefined);
  /** The size of the text in the last paint. */
  const painted = useRef(size);
  /** The first row when older ones were last asked for. Until it changes, they are on their way. */
  const asked = useRef<string | undefined>(undefined);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const first = items[0]?.id;
  const loading = hasOlder && online && first !== undefined && asked.current === first;
  /** The messages from other bots, the subagents and the steps that he opened. Kept here, as rows
      out of sight are not. */
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());
  /** The item that he pressed, until it has its new height: the press moves only what is below. */
  const pressed = useRef<string | undefined>(undefined);
  /** While what he opened unfolds, the end is near and is not where he reads. */
  const unfolds = useRef(0);
  /** The item that began above the view and closes by itself: what follows it stays to the end. */
  const folds = useRef<{ key?: unknown; until: number }>({ until: 0 });
  const toggle = useCallback(
    (id: string, within?: Item, keepsEnd?: boolean) => {
      // He reads what he opened: the view must not run to the end past it. A few words that open
      // under the last line are the exception, as they would stay out of sight.
      if (!keepsEnd) atTail.current = false;
      pressed.current = within?.id ?? id;
      if (!opened.has(id) && !keepsEnd) unfolds.current = performance.now() + UNFOLD_MS;
      setOpened(toggled(opened, id, within));
    },
    [opened],
  );
  /** What he pressed in the steps of a turn, and where it stood. They open over their line. */
  const held = useRef<{ at: HTMLElement; block: Element; y: number; until: number }>(undefined);
  const frame = useRef(0);
  const press = useCallback<Press>((at, ids) => {
    const block = at.closest('.steps')!;
    // A step opens downwards: as with the rest that he opens, the view must not run to the end.
    if (at.parentElement !== block) atTail.current = false;
    const until = performance.now() + HOLD_MS;
    held.current = { at, block, y: at.getBoundingClientRect().top, until };
    // Each frame is measured before it is painted: a frame later the pressed line would shake.
    let height = 0;
    const watch = () => {
      if (!held.current) return;
      if (performance.now() > until) {
        held.current = undefined;
        return;
      }
      const now = block.getBoundingClientRect().height;
      if (now !== height) flushSync(redraw);
      height = now;
      frame.current = requestAnimationFrame(watch);
    };
    cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(watch);
    setOpened((was) => {
      const next = new Set(was);
      const closed = ids.map((id) => next.delete(id));
      if (!closed.includes(true)) next.add(ids[0]!);
      return next;
    });
  }, []);

  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroller.current,
    estimateSize: (i) => (lines[i]!.kind === 'day' ? DAY_GUESS : ROW_GUESS),
    getItemKey: (i) => lines[i]!.key,
    // The library rounds heights to whole pixels, which moves the gaps off the mock's.
    measureElement: (node) => sized(node, ROW_GAP),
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
  // Rows came or went above the view. It has to move by as much, and the list has to know that
  // now, or it draws the rows of another place. The library can do this itself, but in WebKit it
  // waits for the wheel to rest, and shows those other rows until then.
  /** The row he reads, to be put where it stood in the view once the rows are measured. */
  let keep: { at: number; inView: number; over?: number; grown?: number } | undefined;
  if (scroller.current && painted.current !== size && !atTail.current) {
    // Every height changed. He reads the first message that starts in the view, or the one that
    // fills it, and there the same share of it stays above the view.
    // `over` is what the view holds above the list: a row stands that much lower than it says.
    const over =
      sizer.current!.getBoundingClientRect().top -
      scroller.current.getBoundingClientRect().top +
      scroller.current.scrollTop;
    const row =
      stood.current.find((r) => over + r.start >= stoodTop.current) ?? stood.current[0];
    const at = row ? lines.findIndex((l) => l.key === row.key) : -1;
    if (at >= 0) keep = { at, over, inView: over + row!.start - stoodTop.current, grown: row!.size };
  } else if (scroller.current) {
    for (const row of stood.current) {
      const at =
        lines[row.index]?.key === row.key ? row.index : lines.findIndex((l) => l.key === row.key);
      if (at < 0) continue;
      if (at !== row.index) {
        keep = { at, inView: row.start - scroller.current.scrollTop };
        virtualizer.getTotalSize();
        virtualizer.scrollOffset = virtualizer.measurementsCache[at]!.start - keep.inView;
      }
      break;
    }
  }
  const remember = () => {
    const from = (stoodTop.current = scroller.current!.scrollTop);
    stood.current = virtualizer
      .getVirtualItems()
      // A day moves up to older rows, so it says nothing about where he reads.
      .filter((row) => row.end > from && lines[row.index]?.kind === 'item');
    const key = stood.current[0]?.key;
    const slot = virtualizer.elementsCache.get(key as Key);
    const part = slot && partAt(slot, scroller.current!.getBoundingClientRect().top);
    reading.current = part && { key, part, at: placeIn(slot, part) };
  };
  // At the tail only `follow` moves the view: the library would move it from where it last saw it.
  virtualizer.shouldAdjustScrollPositionOnItemSizeChange = (row, delta, list) => {
    const top = list.scrollOffset ?? 0;
    const now = performance.now();
    // `hold` moves the view for the steps that he pressed.
    const holds = held.current && list.elementsCache.get(row.key)?.contains(held.current.block);
    if (atTail.current || holds) return false;
    // `stay` moves the view, by what came above the part that he reads.
    if (reading.current?.key === row.key && reading.current?.part.isConnected) return false;
    // A reply that comes in grows at its end: inside it, what he reads is above that.
    const line = lines[row.index];
    if (row.end > top && line?.kind === 'item' && line.item.body.type === 'reply') {
      if (line.item.body.streaming || store.reveals.at(line.item, false)) return false;
    }
    // In what he has open, or has just pressed, he reads the part in the view, not what follows.
    const reads = opened.has(String(row.key)) || pressed.current === row.key;
    if (row.start < top && (row.end <= top || !reads)) {
      if (delta < 0) folds.current = { key: row.key, until: now + UNFOLD_MS };
      return true;
    }
    return !reads && delta < 0 && folds.current.key === row.key && now < folds.current.until;
  };

  /** Reads where he is. Only a move up takes him off the tail: what grows below him does not. */
  const look = () => {
    const node = scroller.current!;
    const distance = node.scrollHeight - node.scrollTop - node.clientHeight;
    if (distance < TAIL_PX && performance.now() >= unfolds.current) atTail.current = true;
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
  /**
   * What he pressed in the steps of a turn stays under the pointer while they open over their line
   * or close. Only where the view has no room for all of them it moves, as far as it must.
   */
  const hold = () => {
    if (!held.current?.at.isConnected) return;
    const { at, block, y } = held.current;
    const node = scroller.current!;
    sizer.current!.style.height = `${virtualizer.getTotalSize()}px`;
    const view = node.getBoundingClientRect();
    const steps = block.getBoundingClientRect();
    const by = Math.max(at.getBoundingClientRect().top - y, steps.bottom - view.bottom);
    node.scrollTop += Math.min(by, steps.top - view.top);
    virtualizer.scrollOffset = lastTop.current = node.scrollTop;
  };
  /** A picture that got its size in the reply that he reads moves none of what he sees. */
  const stay = () => {
    const was = reading.current;
    const slot = was?.part.closest('.slot');
    if (!was || !slot || atTail.current) return;
    const by = placeIn(slot, was.part) - was.at;
    if (Math.abs(by) < 1) return;
    sizer.current!.style.height = `${virtualizer.getTotalSize()}px`;
    scroller.current!.scrollTop += by;
    virtualizer.scrollOffset = lastTop.current = scroller.current!.scrollTop;
  };
  const toEnd = () => {
    atTail.current = true;
    lastTop.current = 0;
    follow();
  };
  /**
   * Puts an opened conversation where he reads from, once its rows are measured. The end is where
   * a list starts, so only a first unread reply above the last screen moves it.
   */
  const settle = () => {
    const node = scroller.current!;
    const list = sizer.current!;
    const at = lines.findIndex((l) => l.kind === 'item' && l.item.id === firstNewId);
    if (firstNewId !== null && atTail.current) {
      // Its row has not arrived, or no row is drawn yet, or the page still has the heights from
      // before the measuring.
      if (at < 0 || list.childElementCount === 0) return;
      if (Math.abs(parseFloat(list.style.height) - virtualizer.getTotalSize()) > 1) return;
      // Its day, if it is the first of one, comes into view with it.
      const from = lines[at - 1]?.kind === 'day' ? at - 1 : at;
      const start = virtualizer.measurementsCache[from]!.start;
      const listTop =
        list.getBoundingClientRect().top - node.getBoundingClientRect().top + node.scrollTop;
      const top = listTop + start - ROW_GAP;
      if (node.scrollHeight - node.clientHeight - top >= TAIL_PX) {
        atTail.current = false;
        node.scrollTop = top;
        virtualizer.scrollOffset = node.scrollTop;
        seen.current = latest.current;
        look();
      }
    }
    opening.current = false;
  };
  /** Near the top, asks once for the rows above. */
  const wantOlder = () => {
    const node = scroller.current!;
    // Until he is where he reads from, or has moved, the top of the list is not where he is.
    if ((opening.current && atTail.current) || !hasOlder || !online || first === undefined) return;
    if (asked.current === first || node.scrollTop > OLDER_SCREENS * node.clientHeight) return;
    asked.current = first;
    redraw();
    void store.send({ method: 'loadOlder', params: { conversationId: id } });
  };
  // What was asked for on a connection that is gone does not come.
  useEffect(() => {
    if (link !== 'online') asked.current = undefined;
  }, [link]);

  const found = find.use();
  const finding = found?.conversationId === id ? found : null;
  const finds = finding !== null;
  /** The last go of the find that the view has done. */
  const gone = useRef(0);
  /** The one that it is at, and how often it has moved for it. */
  const going = useRef({ goes: 0, tries: 0 });
  /** There is room for the bar above the first message: a match there would be under it. */
  const [room, setRoom] = useState(false);
  if (room && !finding) setRoom(false);
  /**
   * Puts the match that he goes to in sight: the marked words, as a message can be taller than the
   * view. A row far away is not drawn yet and its place is a guess, so this goes on with each
   * paint until the words stand where they are seen.
   */
  const goTo = (goes: number, at: number, slot: Element | null, words: Range | null | undefined) => {
    const node = scroller.current!;
    const line = lines[at];
    // The row is on its way from the core.
    if (line?.kind !== 'item') return;
    if (line.item.body.type === 'peer' && !opened.has(line.item.id)) return toggle(line.item.id);
    // The core says where the words are, and then this goes on.
    if (slot && words === undefined) return;
    const view = node.getBoundingClientRect();
    const guess = virtualizer.measurementsCache[at]!;
    const list = sizer.current!.getBoundingClientRect().top;
    const box = slot
      ? (words ?? slot).getBoundingClientRect()
      : new DOMRect(view.left, list + guess.start, view.width, guess.size);
    const bar = document.querySelector('[data-find-bar]')?.getBoundingClientRect();
    const under = !!bar && box.top < bar.bottom + SIGHT_PX && box.right > bar.left && box.left < bar.right;
    const seen =
      !under &&
      box.top >= view.top + SIGHT_PX &&
      box.bottom <= view.top + node.clientHeight - SIGHT_PX;
    const from = node.scrollTop;
    if (going.current.goes !== goes) going.current = { goes, tries: 0 };
    if ((!slot || !seen) && going.current.tries++ < MOST_TRIES) {
      held.current = undefined;
      atTail.current = false;
      opening.current = false;
      node.scrollTop += box.top - view.top - (node.clientHeight - box.height) / 2;
      virtualizer.scrollOffset = lastTop.current = node.scrollTop;
      look();
      remember();
      if (!slot || Math.abs(node.scrollTop - from) >= 1) return redraw();
      // The top of the chat is reached, and the words are still under the bar.
      if (under && !room) return setRoom(true);
    }
    gone.current = goes;
    if (words && slot) showAcross(words, slot);
  };
  const [marks] = useState(() => createMarks(store, () => markNow.current()));
  /** Marks what is found in the rows that are drawn, and goes to the match if he asked for it. */
  const mark = () => {
    if (!finding) return;
    if (finding.at === null) gone.current = finding.goes;
    if (!finding.text.trim()) return marks.clear();
    const at = lines.findIndex((l) => l.kind === 'item' && l.item.id === finding.at);
    const slot = sizer.current!.querySelector(`.slot[data-index="${at}"]`);
    const words = marks.paint(sizer.current!.querySelectorAll('.slot'), finding.text, slot);
    if (gone.current !== finding.goes) goTo(finding.goes, at, slot, words);
  };
  const markNow = useRef(mark);
  useLayoutEffect(() => {
    markNow.current = mark;
  });
  useEffect(() => {
    if (finds) return () => marks.clear();
  }, [finds, marks]);

  // What he just sent comes into sight, wherever he was reading.
  const own = items.filter((i) => i.body.type === 'user').length + waiting.length;
  const before = useRef({ first, own });
  useLayoutEffect(() => {
    const was = before.current;
    before.current = { first, own };
    // The first rows of a conversation are not news, and neither are older ones.
    if (was.first === undefined) return;
    const above = items.slice(0, Math.max(0, items.findIndex((i) => i.id === was.first)));
    if (own - above.filter((i) => i.body.type === 'user').length > was.own) toEnd();
  }, [own, first, items]);

  /** The rows that came while it is open, and what he sent that is no message yet: each moves
      once, the first time it is drawn, and only at the tail. What was there at the start is not
      news. */
  const came = useCore((s) => s.conversation!.came);
  const [moved] = useState(
    () => new Set([...items.map((item) => item.id), ...came, ...waiting.map((note) => `note:${note.id}`)]),
  );
  /** The dimmed rows of the last paint. */
  const notesBefore = useRef(waiting.length);
  const slotOf = (key: string) => {
    const at = lines.findIndex((line) => line.key === key);
    return sizer.current!.querySelector<HTMLElement>(`[data-index="${at}"]`);
  };
  const moveIn = () => {
    const landed = waiting.length < notesBefore.current;
    notesBefore.current = waiting.length;
    const news = [...came, ...waiting.map((note) => `note:${note.id}`)].filter((key) => !moved.has(key));
    for (const key of news) {
      // `came` names a row before the row comes.
      const line = lines.find((l) => l.key === key);
      if (!line) continue;
      moved.add(key);
      const slot = atTail.current ? slotOf(key) : null;
      if (!slot) continue;
      if (line.kind === 'note') comeIn(slot, 'sent');
      else if (line.kind !== 'item') continue;
      // The line of a turn that ended, whether it worked or failed.
      else if (line.item.body.type === 'worked' || line.item.body.type === 'failed') comeIn(slot, 'worked');
      else if (line.item.body.type === 'receipt') comeIn(slot, 'receipt');
      else if (line.item.body.type === 'user') comeIn(slot, landed ? 'landed' : 'sent');
    }
  };
  // The status line of a turn that ended goes, and its slot with it.
  useLayoutEffect(() => {
    if (!left) return;
    const slot = slotOf('left');
    if (slot) goOut(slot, () => setLeft(null));
    else setLeft(null);
    // Once for each status line that goes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [left]);

  // Every change is measured and keeps the tail in sight, before it is painted. A height kept from
  // before a row changed puts rows over each other, and the report of a new size comes late, or
  // never to a window that is hidden.
  useLayoutEffect(() => {
    moveIn();
    for (const node of sizer.current!.children) {
      goOn(node);
      // Not `measureElement`: it reads nothing while a scroll goes on, as when a reply streams.
      const index = virtualizer.indexFromElement(node as HTMLDivElement);
      virtualizer.resizeItem(index, sized(node, ROW_GAP));
    }
    if (keep) {
      // After the measuring: a new row can stand in the view, above the one he reads.
      // The list takes its new height now, or the view cannot go as far as the row.
      sizer.current!.style.height = `${virtualizer.getTotalSize()}px`;
      const row = virtualizer.measurementsCache[keep.at]!;
      const share = keep.grown && keep.inView < 0 ? row.size / keep.grown : 1;
      scroller.current!.scrollTop = (keep.over ?? 0) + row.start - keep.inView * share;
      virtualizer.scrollOffset = lastTop.current = scroller.current!.scrollTop;
    } else stay();
    painted.current = size;
    pressed.current = undefined;
    hold();
    follow();
    if (opening.current && items.length > 0) settle();
    remember();
    mark();
    wantOlder();
    placeTimes();
  });

  // So does what changes without one: a row that grows by itself, a foot that changes height.
  const followNow = useRef(follow);
  useEffect(() => {
    followNow.current = follow;
  });
  useLayoutEffect(() => {
    const sizes = new ResizeObserver(() => {
      followNow.current();
      placeTimes();
    });
    sizes.observe(scroller.current!);
    sizes.observe(sizer.current!);
    // PageUp and the like move the view, as the wheel does.
    const onKey = ({ key }: KeyboardEvent) => {
      if (SCROLL_KEY.test(key)) held.current = undefined;
    };
    window.addEventListener('keydown', onKey, true);
    return () => {
      sizes.disconnect();
      window.removeEventListener('keydown', onKey, true);
      held.current = undefined;
    };
  }, []);

  return (
    <div
      className="scroll"
      // PageUp, PageDown and ⌘↑ find the chat by this.
      data-transcript=""
      ref={scroller}
      // He moves it himself.
      onWheel={() => (held.current = undefined)}
      onScroll={() => {
        look();
        remember();
        wantOlder();
        placeTimes();
      }}
      // A time is about to show: what floats over the chat may have changed since.
      onPointerOver={placeTimes}
    >
      <div className={room ? 'tr roomy' : 'tr'}>
        {loading && (
          <p className="older" role="status">
            Loading earlier messages…
          </p>
        )}
        <SubagentNews items={items} />
        <ReplyNews items={items} />
        {/* A log that says nothing by itself: `ReplyNews` says what is new. */}
        <div
          className="sizer"
          role="log"
          aria-label="Messages"
          aria-live="off"
          ref={sizer}
          style={{ height: virtualizer.getTotalSize() }}
        >
          <Grown.Provider value={redraw}>
            {virtualizer.getVirtualItems().map((row) => {
              const line = lines[row.index]!;
              return (
                <div
                  key={row.key}
                  className={line.kind === 'day' ? 'dayslot' : 'slot'}
                  data-index={row.index}
                  data-item={line.kind === 'item' ? line.at : undefined}
                  ref={virtualizer.measureElement}
                  style={{ transform: `translateY(${row.start}px)` }}
                >
                  {line.kind === 'day' ? (
                    <Day timeMs={line.timeMs} />
                  ) : line.kind === 'item' ? (
                    <>
                      {line.item.id === firstNewId && (
                        <div className="newline" role="separator">
                          <span>New</span>
                        </div>
                      )}
                      <Row item={line.item} opened={opened} toggle={toggle} press={press} />
                    </>
                  ) : line.kind === 'note' ? (
                    <SentRow note={line.note} textKey={id} conversationId={id} />
                  ) : line.kind === 'left' ? (
                    left && <Status status={left} opened={opened} press={press} />
                  ) : (
                    status && <Status status={status} opened={opened} press={press} />
                  )}
                </div>
              );
            })}
          </Grown.Provider>
        </div>
        {/* Also there when he is near: ⌘↓ clicks it. */}
        <div className="down" hidden={!far}>
          <button
            type="button"
            data-act="newest"
            onClick={toEnd}
            aria-label={
              seen.current === tail ? 'Go to bottom' : 'Go to bottom, new messages below'
            }
          >
            <ChevronDown size={16} />
            {seen.current !== tail && <span className="down-dot" />}
          </button>
        </div>
      </div>
    </div>
  );
}
