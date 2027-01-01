// The content of the pictures that the screen draws, as `data:` URLs, by their id. An id says its
// content, so what was read once stays good.

/** Over this, what nothing shows is dropped, the oldest use first. A character is a byte. */
const LIMIT = 64 * 1024 * 1024;

export type PictureCache = ReturnType<typeof createPictureCache>;

export function createPictureCache(read: (id: string) => Promise<string>, limit = LIMIT) {
  /** In the order of use, the oldest first. */
  const held = new Map<string, string>();
  /** How many places show each id now. */
  const shown = new Map<string, number>();
  const reading = new Set<string>();
  /** The ids whose last read failed. */
  const unread = new Set<string>();
  const listeners = new Set<() => void>();
  let size = 0;

  function put(key: string, url: string) {
    size += url.length - (held.get(key)?.length ?? 0);
    held.delete(key);
    held.set(key, url);
    for (const [old, content] of held) {
      if (size <= limit) break;
      if (shown.has(old)) continue;
      held.delete(old);
      size -= content.length;
    }
    unread.delete(key);
    tell();
  }

  function tell() {
    for (const listener of listeners) listener();
  }

  function fetch(id: string) {
    if (held.has(id) || reading.has(id)) return;
    reading.add(id);
    void read(id)
      // A failed read is no answer: no content is kept of it, and it is asked again.
      .then(
        (url) => put(id, url),
        () => {
          unread.add(id);
          tell();
        },
      )
      .finally(() => reading.delete(id));
  }

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    get: (key: string) => held.get(key),
    failed: (id: string) => unread.has(id),
    /** Content that the screen has by itself, under a key of its own. */
    put,
    /** A place shows the picture from now on, until the answer is called. */
    hold(id: string) {
      shown.set(id, (shown.get(id) ?? 0) + 1);
      const url = held.get(id);
      if (url !== undefined) {
        held.delete(id);
        held.set(id, url);
      }
      fetch(id);
      return () => {
        const left = shown.get(id)! - 1;
        if (left) shown.set(id, left);
        else shown.delete(id);
      };
    },
    /** Reads what is shown and is not there: a read of it failed. */
    again() {
      for (const id of shown.keys()) fetch(id);
    },
  };
}
