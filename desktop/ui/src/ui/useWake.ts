// He is back at the window, or the network is back: the core makes sure of its connection.
import { useEffect } from 'react';
import { useCoreStore } from './core';

const EVENTS = ['focus', 'online'] as const;

export function useWake() {
  const store = useCoreStore();
  useEffect(() => {
    const wake = () => void store.attempt({ method: 'wake', params: {} });
    for (const event of EVENTS) window.addEventListener(event, wake);
    return () => {
      for (const event of EVENTS) window.removeEventListener(event, wake);
    };
  }, [store]);
}
