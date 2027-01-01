// A reply that comes in one burst shows at a steady pace, with a soft edge (docs/design.md,
// "Chat"). Only how it is drawn: the reveals are kept apart from the rows, which come and go as
// he scrolls. A reveal starts when a push brings a reply that streams, drawn or not yet.
import type { Change, Item } from './types';

/** The least pace, in characters per second: text that comes slower is not held back. */
const PACE = 240;
/** The longest that text which is here waits to show. */
const MOST_MS = 2000;
/** What showed in this long is on the soft edge. */
export const EDGE_MS = 240;

type Reply = Extract<Item['body'], { type: 'reply' }>;

/** One pace: from `at` characters at `start`, on to `target`. */
interface Run {
  start: number;
  at: number;
  rate: number;
  target: number;
}

/** The characters that show, and those of them that are in full ink. */
export interface Reveal {
  shown: number;
  solid: number;
}

/** What the pace runs over: the words of a reply, without its pictures and files. */
export const wordsOf = ({ markdown, parts }: Reply) =>
  parts.length
    ? parts.flatMap((part) => (part.type === 'markdown' ? [part.text] : [])).join('\n\n')
    : markdown;

/** The items that a patch brought or changed, as they are now. */
export function changedBy(change: Change, items: readonly Item[]): readonly Item[] {
  switch (change.type) {
    case 'itemAdded':
    case 'itemReplaced':
      return [change.item];
    case 'itemsInserted':
      return change.items;
    case 'textAppended': {
      const item = items.findLast((held) => held.id === change.itemId);
      return item ? [item] : [];
    }
    default:
      return [];
  }
}

const passed = ({ start, at, rate, target }: Run, now: number) =>
  Math.max(at, Math.min(target, at + ((now - start) * rate) / 1000));

/** Where the reveal was at a time: on the run of that time. */
const shownAt = (runs: readonly Run[], now: number) =>
  Math.floor(passed(runs.findLast((run) => run.start <= now) ?? runs[0]!, now));

/** The end of the word that `at` is in: half a word never shows. */
function wordEnd(text: string, at: number): number {
  if (at >= text.length) return text.length;
  const next = text.slice(at).search(/\s/);
  return next < 0 ? text.length : at + next;
}

export function createReveals(now: () => number = () => performance.now()) {
  /** The runs of each reply that has streamed, by its item. Only the last ones are kept. */
  const held = new Map<string, Run[]>();

  return {
    /** An item as a push left it. */
    heard({ id, body }: Item) {
      if (body.type !== 'reply') return;
      let runs = held.get(id);
      // One that does not stream when it first comes is history: it shows at once.
      if (!runs && !body.streaming) return;
      const target = wordsOf(body).length;
      const last = runs?.at(-1);
      if (last?.target === target) return;
      const time = now();
      const at = last ? Math.min(passed(last, time), target) : 0;
      const rate = Math.max(PACE, ((target - at) * 1000) / MOST_MS);
      if (!runs) held.set(id, (runs = []));
      // The edge looks no further back than this.
      while (runs.length > 1 && runs[1]!.start <= time - EDGE_MS) runs.shift();
      runs.push({ start: time, at, rate, target });
    },

    /** How far a reply shows now. `null`: all of it, in full ink. `still`: nothing moves. */
    at({ id, body }: Item, still: boolean): Reveal | null {
      const runs = held.get(id);
      if (!runs || still || body.type !== 'reply') return null;
      const text = wordsOf(body);
      const time = now();
      const shown = wordEnd(text, shownAt(runs, time));
      const solid = Math.min(shown, shownAt(runs, time - EDGE_MS));
      return solid < text.length ? { shown, solid } : null;
    },

    /** The conversation is left. */
    clear() {
      held.clear();
    },
  };
}
