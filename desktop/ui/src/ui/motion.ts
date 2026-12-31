// What moves asks here whether it may.
import { useSyncExternalStore } from 'react';

export const EASE_OUT = 'cubic-bezier(.22, 1, .36, 1)';

const query = () => window.matchMedia('(prefers-reduced-motion: reduce)');

export const reducedMotion = () => query().matches;

function subscribe(listener: () => void) {
  const asked = query();
  asked.addEventListener('change', listener);
  return () => asked.removeEventListener('change', listener);
}

export const useReducedMotion = () => useSyncExternalStore(subscribe, reducedMotion);
