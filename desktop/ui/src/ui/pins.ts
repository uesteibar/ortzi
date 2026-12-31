// Pinning a session, and the row of a menu for it, which the pin of a bot has too.
import { Pin as PinIcon, PinOff } from 'lucide-react';
import { createElement } from 'react';
import type { CoreStore } from '../core/store';
import type { Pin } from '../core/types';
import { MENU_ICON_PX, type MenuItem } from './Menu';

export const pinItem = (pinned: boolean, run: () => void): MenuItem => ({
  label: pinned ? 'Unpin' : 'Pin to top',
  lead: createElement(pinned ? PinOff : PinIcon, { size: MENU_ICON_PX }),
  run,
});

export function togglePinnedSession(store: CoreStore, conversationId: string, pin: Pin) {
  if (!pin.allowed) return;
  const params = { conversationId, pinned: !pin.pinned };
  void store.send({ method: 'setSessionPinned', params });
}

/** The row of a menu. None where the pin cannot be changed. */
export const pinItems = (store: CoreStore, conversationId: string, pin: Pin): MenuItem[] =>
  pin.allowed
    ? [pinItem(pin.pinned, () => togglePinnedSession(store, conversationId, pin))]
    : [];
