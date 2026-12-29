/**
 * `next`, with every part that equals its part in `prev` replaced by that part. A component that
 * draws an unchanged part then sees the same object and does not draw again.
 */
export function share<T>(prev: unknown, next: T): T {
  if (prev === next || !isObject(prev) || !isObject(next)) return next;
  if (Array.isArray(next)) {
    if (!Array.isArray(prev)) return next;
    // Rows move, so a row is matched by its id and not by its place.
    const before = new Map(prev.map((value, index) => [keyOf(value, index), value]));
    const out = next.map((value, index) => share(before.get(keyOf(value, index)), value));
    const same = out.length === prev.length && out.every((value, i) => value === prev[i]);
    return (same ? prev : out) as T;
  }
  const keys = Object.keys(next);
  const out: Record<string, unknown> = {};
  let same = keys.length === Object.keys(prev).length;
  for (const key of keys) {
    const was = (prev as Record<string, unknown>)[key];
    out[key] = share(was, (next as Record<string, unknown>)[key]);
    same &&= out[key] === was;
  }
  return (same ? prev : out) as T;
}

const isObject = (value: unknown): value is object => typeof value === 'object' && value !== null;

function keyOf(value: unknown, index: number): unknown {
  if (!isObject(value)) return index;
  const row = value as { conversationId?: unknown; id?: unknown };
  return row.conversationId ?? row.id ?? index;
}
