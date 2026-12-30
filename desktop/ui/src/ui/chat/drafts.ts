// What he typed and has not sent, per conversation, for as long as the app runs.
const texts = new Map<string, string>();
const listeners = new Set<() => void>();

function changed() {
  for (const listener of listeners) listener();
}

/**
 * A field shows its text from here, so that what is put back after he left and returned, such as a
 * refused first message, is in the field that he has now.
 */
export const drafts = {
  get: (key: string) => texts.get(key),
  /** Is there text in any field? */
  any: () => [...texts.values()].some((text) => text.trim() !== ''),
  set(key: string, text: string) {
    texts.set(key, text);
    changed();
  },
  delete(key: string) {
    texts.delete(key);
    changed();
  },
  subscribe(listener: () => void) {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};
