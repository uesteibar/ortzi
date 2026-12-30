// Pinning a session, and the words for it, which the pin of a bot has too.
import type { CoreStore } from '../core/store';
import type { Pin } from '../core/types';
import type { MenuItem } from './Menu';

export const pinLabel = (pinned: boolean) => (pinned ? 'Unpin' : 'Pin to top');

export function togglePinnedSession(store: CoreStore, conversationId: string, pin: Pin) {
  if (!pin.allowed) return;
  const params = { conversationId, pinned: !pin.pinned };
  void store.send({ method: 'setSessionPinned', params });
}

/** The row of a menu. None where the pin cannot be changed. */
export const pinItems = (store: CoreStore, conversationId: string, pin: Pin): MenuItem[] =>
  pin.allowed
    ? [{ label: pinLabel(pin.pinned), run: () => togglePinnedSession(store, conversationId, pin) }]
    : [];
