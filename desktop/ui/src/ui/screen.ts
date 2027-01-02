// What is open over the screen. It is gone after a reload.
import { useEffect, useSyncExternalStore } from 'react';
import type { FileOf } from '../core/transport';
import type { FileRef } from '../core/types';
import type { GroupId } from './keymap';

export function value<T>(initial: T) {
  let now = initial;
  const listeners = new Set<() => void>();
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  };
  const get = () => now;
  return {
    get,
    set(next: T) {
      now = next;
      for (const listener of listeners) listener();
    },
    use: () => useSyncExternalStore(subscribe, get),
    /** Whether it is `one`. Only what this changes for is drawn again. */
    useIs: (one: T) => useSyncExternalStore(subscribe, () => now === one),
  };
}

/** The finder, or the same panel showing only places. */
export type Finder =
  | { mode: 'search' }
  | { mode: 'places' };

export const finder = value<Finder | null>(null);

export interface OpenPanel {
  title: string;
  /** A click, or the menu of a row, holds the panel open without the pointer. */
  held: boolean;
}

/** The panel that is open beside the bots. */
export const railPanel = value<OpenPanel | null>(null);

/** The title of the panel with the tally. */
export const QUOTA = 'Quota';

/** The Settings panel is open. */
export const settings = value(false);

/** He signed in on the Connect screen in this run: his bots come in when they first come. */
export const signedIn = value(false);

/**
 * The chat whose approvals page he asked for before its approvals were read: the page opens when
 * they are. Whatever he does before that ends the wait.
 */
export const approvalsAwaited = value<string | null>(null);

/** The help sheet: the group that it shows first. */
export const help = value<GroupId | null>(null);

/** The pictures of one message, over the whole window. */
export interface Viewed {
  conversationId: string;
  itemId: string;
  pictures: readonly FileRef[];
  /** The one that it opened with. */
  at: number;
  /** What he pressed. It gets the focus back. */
  from: HTMLElement;
}

export const viewer = value<Viewed | null>(null);

/** A page that a bot opened, over the whole window. */
export interface PageShown {
  of: FileOf;
  label: string;
  file: FileRef;
  /** What he pressed. It gets the focus back. */
  from: HTMLElement;
}

export const pageViewer = value<PageShown | null>(null);

/** The session row whose title is being written. */
export const renamingRow = value<string | null>(null);

/** The same for a row of the Pinned section, which the session has beside the one in its project. */
export const renamingPinned = value<string | null>(null);

/** The session whose title is being written over its chat. */
export const renamingChat = value<string | null>(null);

/**
 * The stops of tasks that are asked for, by `conversationId|taskId`: `null` while the order is out,
 * else why the gateway refused it.
 */
export const stops = value<Readonly<Record<string, string | null>>>({});

/** A field goes with its row or header: it is not there when he comes back. */
export function useForgetRename(renaming: typeof renamingRow, id: string) {
  useEffect(
    () => () => {
      if (renaming.get() === id) renaming.set(null);
    },
    [renaming, id],
  );
}
