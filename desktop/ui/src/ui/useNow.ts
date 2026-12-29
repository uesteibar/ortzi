import { useSyncExternalStore } from 'react';

// One timer for every label that counts. A component draws again only when its label changes.
const listeners = new Set<() => void>();
let timer: number | undefined;

function subscribe(listener: () => void) {
  listeners.add(listener);
  timer ??= window.setInterval(() => listeners.forEach((l) => l()), 1000);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) {
      clearInterval(timer);
      timer = undefined;
    }
  };
}

export function useNow<T extends string>(label: (now: number) => T): T {
  return useSyncExternalStore(subscribe, () => label(Date.now()));
}
