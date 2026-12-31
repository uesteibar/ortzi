// What of a conversation is news to him who hears the screen.
import type { Item } from '../../core/types';

/** The words of a reply that no longer grows. */
const whole = ({ body }: Item) =>
  body.type === 'reply' && !body.streaming ? body.markdown.trim() : null;

/**
 * The replies that are whole in `now` and were not news before: those that grew here, and those that
 * arrived below the first item that was here. Older rows that come above are not among them, and
 * neither is a history that comes to a chat that showed nothing.
 */
export function newReplies(was: readonly Item[], now: readonly Item[]): Item[] {
  if (!was.length) return [];
  const before = new Map(was.map((item) => [item.id, item]));
  const kept = new Set(now.map((item) => item.id));
  // The words of the replies that are gone: one that comes with them has only another id.
  const gone = new Set(was.filter((item) => !kept.has(item.id)).map(whole));
  const firstKnown = now.findIndex((item) => before.has(item.id));
  return now.filter((item, at) => {
    const words = whole(item);
    if (words === null) return false;
    const old = before.get(item.id);
    if (old) return whole(old) === null;
    return at > firstKnown && !gone.has(words);
  });
}
