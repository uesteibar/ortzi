import { useEffect, useSyncExternalStore } from 'react';
import { useCoreStore } from './core';

/**
 * The content of the picture `id` as a `data:` URL, `null` until it is read. `from` is what names
 * it, a face or a file: when the core gives that again, a read that failed is asked again.
 */
export function useContent(id: string | null, from: object): string | null {
  const { pictures } = useCoreStore();
  const url = useSyncExternalStore(pictures.subscribe, () =>
    id === null ? null : (pictures.get(id) ?? null),
  );
  useEffect(() => (id === null ? undefined : pictures.hold(id)), [pictures, id, from]);
  return url;
}

/** The last read of `id` failed. */
export function useUnread(id: string | null): boolean {
  const { pictures } = useCoreStore();
  return useSyncExternalStore(pictures.subscribe, () => id !== null && pictures.failed(id));
}
