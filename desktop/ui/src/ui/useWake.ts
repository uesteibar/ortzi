// He is back at the window, or the network is back: the core makes sure of its connection.
// While the window is out of sight, minimized or hidden and not only without focus, the core
// is paused.
import { useEffect } from 'react';
import { useCore, useCoreStore } from './core';

const EVENTS = ['focus', 'online'] as const;

export function useWake() {
  const store = useCoreStore();
  // With the first roster the core takes calls.
  const reached = useCore((s) => s.roster !== null);
  useEffect(() => {
    const wake = () => void store.attempt({ method: 'wake', params: {} });
    for (const event of EVENTS) window.addEventListener(event, wake);
    return () => {
      for (const event of EVENTS) window.removeEventListener(event, wake);
    };
  }, [store]);
  useEffect(() => {
    if (!reached) return;
    const tell = () => {
      const method = document.visibilityState === 'hidden' ? 'pause' : 'resume';
      void store.attempt({ method, params: {} });
    };
    // Also at the start: a page that was loaded again left its core paused on the way out.
    tell();
    document.addEventListener('visibilitychange', tell);
    return () => document.removeEventListener('visibilitychange', tell);
  }, [store, reached]);
}
