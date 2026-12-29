import { createContext, useContext, useSyncExternalStore } from 'react';
import type { CoreState, CoreStore } from '../core/store';

export const CoreContext = createContext<CoreStore | null>(null);

export function useCoreStore(): CoreStore {
  return useContext(CoreContext)!;
}

/** The component draws again only when what it selects changes. */
export function useCore<T>(select: (state: CoreState) => T): T {
  const store = useCoreStore();
  return useSyncExternalStore(store.subscribe, () => select(store.getState()));
}
