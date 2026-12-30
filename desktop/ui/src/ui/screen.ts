// What is open over the screen. It is gone after a reload.
import { useSyncExternalStore } from 'react';

export function value<T>(initial: T) {
  let now = initial;
  const listeners = new Set<() => void>();
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  };
  const get = () => now;
  return {
    get,
    set(next: T) {
      now = next;
      for (const listener of listeners) listener();
    },
    use: () => useSyncExternalStore(subscribe, get),
  };
}

/** The finder, or the same panel showing only places. */
export type Finder =
  | { mode: 'search' }
  | { mode: 'places' };

export const finder = value<Finder | null>(null);
