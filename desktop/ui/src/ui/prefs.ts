// What only this screen remembers. It is kept in localStorage and never reaches the core.
import { useSyncExternalStore } from 'react';
import type { ModelStore } from '../core/store';
import type { ModelPrefs } from '../core/types';

const KEY = 'ortzi.ui';

export interface Prefs {
  /** The bots column: a rail of faces or a list with names. */
  bots: 'rail' | 'list';
  /** The side of the window where the bots and the sessions stand. */
  side: 'left' | 'right';
  /** Collapsed projects, by `foldKey`. */
  folded: Record<string, boolean>;
  /** The bots whose sessions column he closed. */
  closed: Record<string, boolean>;
  /** The conversation to show again after a reload. */
  lastId: string | null;
  /** The bots he pinned to the top, in the order in which he pinned them. */
  pinned: string[];
  /** The size of the text of a chat, in px. */
  textSize?: number;
  /** What the core says to store of his models, whole. */
  models?: ModelPrefs;
  /** Stable UUID identifying this Mac installation to the push daemon. */
  pushDeviceId?: string;
  /** Push daemon HTTP base URL (configuration, never in code). */
  pushAddress?: string;
  /** Whether macOS notifications are enabled on this Mac (local choice; default true). */
  notificationsOnMac?: boolean;
}

export const foldKey = (botId: string, projectId: string | null) => `${botId}|${projectId ?? ''}`;

function load(): Prefs {
  const fresh: Prefs = {
    bots: 'rail',
    side: 'left',
    folded: {},
    closed: {},
    lastId: null,
    pinned: [],
  };
  try {
    const kept = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Prefs>;
    return { ...fresh, ...kept, side: kept.side === 'right' ? 'right' : 'left' };
  } catch {
    return fresh; // storage is blocked or holds something else
  }
}

let prefs: Prefs | null = null;
const listeners = new Set<() => void>();

export function getPrefs(): Prefs {
  return (prefs ??= load());
}

export const pinnedBots = () => getPrefs().pinned;

/** Returns this Mac's stable UUID device id, creating and persisting it once. */
export function ensureDeviceId(): string {
  const existing = getPrefs().pushDeviceId?.trim();
  if (existing) return existing;
  const fresh =
    typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
      ? crypto.randomUUID()
      : '00000000-0000-4000-8000-000000000000';
  setPrefs(() => ({ pushDeviceId: fresh }));
  return fresh;
}

export const modelStore: ModelStore = {
  stored: () => getPrefs().models,
  store: (models) => setPrefs(() => ({ models })),
};

export function setPinned(botId: string, pinned: boolean) {
  setPrefs((p) => {
    const others = p.pinned.filter((id) => id !== botId);
    return { pinned: pinned ? [...others, botId] : others };
  });
}

/** A session that he opens or starts opens its project. */
export function unfold(botId: string, projectId: string | null) {
  const key = foldKey(botId, projectId);
  if (getPrefs().folded[key]) setPrefs((p) => ({ folded: { ...p.folded, [key]: false } }));
}

export function setPrefs(change: (now: Prefs) => Partial<Prefs>) {
  const now = getPrefs();
  prefs = { ...now, ...change(now) };
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    // It then lasts until the window closes.
  }
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export function usePrefs<T>(select: (prefs: Prefs) => T): T {
  return useSyncExternalStore(subscribe, () => select(getPrefs()));
}
