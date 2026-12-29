// Esc closes what was opened last. Each open thing registers how to close itself.
import { useEffect, useRef } from 'react';

const layers: { close(): void }[] = [];

/** Closes the top layer. False when nothing is open. */
export function escapeTop(): boolean {
  layers.at(-1)?.close();
  return layers.length > 0;
}

export function useEscape(open: boolean, close: () => void) {
  const latest = useRef(close);
  useEffect(() => {
    latest.current = close;
  });
  useEffect(() => {
    if (!open) return;
    const layer = { close: () => latest.current() };
    layers.push(layer);
    return () => void layers.splice(layers.indexOf(layer), 1);
  }, [open]);
}
