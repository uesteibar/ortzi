// What the list of a conversation holds, from the top: the messages, the day above the first of
// each day, what he sent and is no message yet, and the status.
import type { Item } from '../../core/types';
import { sameDay } from '../format';
import type { Sent } from './sent';

export type Line =
  | { kind: 'day'; key: string; timeMs: number | null }
  | { kind: 'item'; key: string; item: Item; at: number }
  | { kind: 'note'; key: string; note: Sent }
  | { kind: 'status'; key: string }
  /** The status line of a turn that ended, while it goes. */
  | { kind: 'left'; key: string };

/** Every message, with the day above the first of each. */
export function messageLines(items: readonly Item[]): Line[] {
  const lines: Line[] = [];
  let last: number | undefined;
  items.forEach((item, at) => {
    // A row with no time says nothing about its day.
    if (item.timeMs > 0 && (last === undefined || !sameDay(last, item.timeMs))) {
      lines.push({ kind: 'day', key: `day:${item.id}`, timeMs: item.timeMs });
    }
    if (item.timeMs > 0) last = item.timeMs;
    lines.push({ kind: 'item', key: item.id, item, at });
  });
  return lines;
}

/** The messages, then what waits to be one, then the status. */
export function linesOf(
  messages: readonly Line[],
  waiting: readonly Sent[],
  status: boolean,
  now: number,
  left = false,
): Line[] {
  const lines = [...messages];
  if (waiting.length) {
    const last = messages.findLast((l) => l.kind === 'day')?.timeMs;
    if (last == null || !sameDay(last, now)) {
      lines.push({ kind: 'day', key: 'day:note', timeMs: null });
    }
  }
  for (const note of waiting) lines.push({ kind: 'note', key: `note:${note.id}`, note });
  if (left) lines.push({ kind: 'left', key: 'left' });
  if (status) lines.push({ kind: 'status', key: 'status' });
  return lines;
}
