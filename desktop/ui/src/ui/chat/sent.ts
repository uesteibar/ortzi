// What he sent and the core does not have yet: a voice note, or a message with files. Kept off the
// screen, as typed text is (`drafts.ts`), until the core takes it or he discards it.
import { useSyncExternalStore } from 'react';
import type { Picked } from './attached';
import type { Audio } from './recorder';

export interface SentVoice {
  seconds: number;
  audio: Promise<Audio>;
}

export interface SentFiles {
  text: string;
  files: readonly Picked[];
}

export type Sent<What = SentVoice | SentFiles> = What & {
  id: number;
  /** Why the core did not take it. `null` while it works. */
  reason: string | null;
  /** What the conversation held when it was sent, and what other sent things became since. */
  seen: ReadonlySet<string>;
};

/** What the core made of it: `item` is the message that it became, when it became one. */
export type Outcome = { reason: string } | { item: string | null };

type Give = (sent: Sent) => Promise<Outcome>;

const NONE: readonly Sent[] = [];

export function createSentList() {
  /** A list is replaced, never changed: the screen compares it by identity. */
  const lists = new Map<string, readonly Sent[]>();
  const listeners = new Set<() => void>();
  let lastId = 0;

  function keep(key: string, list: readonly Sent[]) {
    if (list.length) lists.set(key, list);
    else lists.delete(key);
    for (const listener of listeners) listener();
  }

  const list = (key: string) => lists.get(key) ?? NONE;
  const without = (key: string, id: number) => list(key).filter((s) => s.id !== id);

  /** Puts it at the end, in the order of sending, and hands it to `give`. */
  async function deliver(key: string, sent: Sent, give: Give) {
    keep(key, [...without(key, sent.id), sent]);
    let outcome: Outcome;
    try {
      outcome = await give(sent);
    } catch (error) {
      outcome = { reason: (error as Error).message };
    }
    if ('reason' in outcome) {
      const { reason } = outcome;
      keep(key, list(key).map((s) => (s.id === sent.id ? { ...s, reason } : s)));
      return;
    }
    const { item } = outcome;
    const rest = without(key, sent.id);
    // The message of this one must not take the row of another.
    keep(key, item ? rest.map((s) => ({ ...s, seen: new Set([...s.seen, item]) })) : rest);
  }

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** What `key` holds, in the order of sending. */
    list,
    /** Is there something that the core does not have? */
    any: () => lists.size > 0,

    add(key: string, what: SentVoice | SentFiles, seen: ReadonlySet<string>, give: Give) {
      return deliver(key, { ...what, id: ++lastId, reason: null, seen }, give);
    },

    /** Sends a refused one again. */
    async retry(key: string, id: number, seen: ReadonlySet<string>, give: Give) {
      const sent = list(key).find((s) => s.id === id);
      if (!sent || sent.reason === null) return;
      await deliver(key, { ...sent, reason: null, seen }, give);
    },

    /** Forgets a refused one. */
    drop(key: string, id: number) {
      keep(key, without(key, id));
    },

    /** A draft changed its place, or became a session. What is on its way stays where it was. */
    move(from: string, to: string) {
      const refused = list(from).filter((s) => s.reason !== null);
      if (from === to || !refused.length) return;
      keep(to, [...list(to), ...refused]);
      keep(
        from,
        list(from).filter((s) => s.reason === null),
      );
    },
  };
}

export const sentList = createSentList();

export const useSent = (key: string) =>
  useSyncExternalStore(sentList.subscribe, () => sentList.list(key));
