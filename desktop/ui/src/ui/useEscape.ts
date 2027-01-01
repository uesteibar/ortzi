// Esc closes what was opened last. Each open thing registers how to close itself.
import { useEffect, useRef } from 'react';

interface Layer {
  close(): void;
  /** Esc closes it before it leaves a field that is not part of it. */
  first: boolean;
}

const layers: Layer[] = [];

/** Closes the top layer. False when nothing is open. */
export function escapeTop(): boolean {
  layers.at(-1)?.close();
  return layers.length > 0;
}

/** Closes the top layer if it goes before a field. */
export const escapeFirst = (): boolean => !!layers.at(-1)?.first && escapeTop();

export function useEscape(open: boolean, close: () => void, first = false) {
  const latest = useRef(close);
  useEffect(() => {
    latest.current = close;
  });
  useEffect(() => {
    if (!open) return;
    const layer = { close: () => latest.current(), first };
    layers.push(layer);
    return () => void layers.splice(layers.indexOf(layer), 1);
  }, [open, first]);
}
