// The find in the open chat: what is looked for, the messages that hold it and the one he is on. The
// core says which messages those are, and goes back through the older ones.
import type { CoreStore } from '../../core/store';
import { value } from '../screen';

export interface Find {
  /** Another one for each time that the bar was opened. */
  opening: number;
  conversationId: string;
  text: string;
  /** The core has said which messages hold this text. */
  known: boolean;
  /** The loaded messages that hold it, the newest first. */
  hits: readonly string[];
  /** The one he is on. It can come here before its row does. */
  at: string | null;
  /** Counts the times that the view has to go to that one. */
  goes: number;
  /** The core looks through the older messages. */
  looking: boolean;
  /** Nothing older holds it, or none can be asked for now. */
  ended: boolean;
}

export const find = value<Find | null>(null);

/** While a reply streams, the messages are gone through this often at most. */
const REFRESH_MS = 250;

let goes = 0;
/** The number of the last thing that was asked, of `text` or of older messages. */
let asks = 0;
/** What is typed is being looked for: a step waits for it. */
let typing: Promise<void> = Promise.resolve();

const change = (next: Partial<Find>) => {
  const now = find.get();
  if (now) find.set({ ...now, ...next });
};

async function hitsOf(store: CoreStore, { conversationId, text }: Find) {
  const answer = await store.attempt<string[]>({
    method: 'findInChat',
    params: { conversationId, text },
  });
  return 'result' in answer ? answer.result : [];
}

const hasOlder = (store: CoreStore) => !!store.getState().conversation?.hasOlder;

/** Whether ↵ can go to an older message than the one he is on. */
export const canGoOlder = (now: Find, older: boolean) =>
  !now.looking && (now.hits.indexOf(now.at ?? '') < now.hits.length - 1 || (older && !!now.text));

/**
 * Opens the bar over a conversation. With a text it goes to the newest message that holds it, far
 * above too: `arrived` begins that once the conversation is here.
 */
export function openFind(conversationId: string, text = '') {
  const looking = !!text;
  const opening = ++asks;
  find.set({
    opening, conversationId, text, known: false, hits: [], at: null, goes, looking, ended: false,
  });
}

/** The bar is over its conversation. */
export function arrived(store: CoreStore) {
  const now = find.get();
  if (now?.looking && now.at === null) void lookOlder(store, now, undefined);
}

export function closeFind(store: CoreStore) {
  const now = find.get();
  if (!now) return;
  asks++;
  find.set(null);
  // Looking for nothing ends what the core still looks for.
  if (now.looking) void hitsOf(store, { ...now, text: '' });
}

/** Another text: the view goes to the newest loaded message that holds it. */
export function lookFor(store: CoreStore, text: string) {
  const mine = ++asks;
  change({ text, known: false, looking: false, ended: false });
  const now = find.get()!;
  typing = hitsOf(store, now).then((hits) => {
    if (mine !== asks) return;
    change({ known: true, hits, at: hits[0] ?? null, goes: hits.length ? ++goes : goes });
  });
}

/** Goes back from message to message, loading what it takes. */
async function lookOlder(store: CoreStore, now: Find, beyond: string | undefined) {
  const mine = ++asks;
  change({ looking: true, ended: false });
  const { conversationId, text } = now;
  const answer = await store.attempt<string | null>({
    method: 'findOlder',
    params: { conversationId, text, beyond },
  });
  if (mine !== asks) return;
  const at = 'result' in answer ? answer.result : null;
  if (at === null) return change({ known: true, looking: false, ended: true });
  const hits = await hitsOf(store, now);
  if (mine === asks) change({ known: true, hits, at, goes: ++goes, looking: false });
}

/** To the next older match (1), or to the next newer one (-1). */
export async function step(store: CoreStore, by: 1 | -1) {
  await typing;
  const now = find.get();
  if (!now?.text || now.looking) return;
  const index = now.at === null ? -1 : now.hits.indexOf(now.at);
  const next = now.hits[index + by];
  if (next !== undefined) change({ at: next, goes: ++goes });
  else if (by > 0 && hasOlder(store)) await lookOlder(store, now, now.at ?? undefined);
  // He is at the end of them: the view goes back to the one he is on.
  else if (now.at !== null) change({ goes: ++goes });
}

let refreshing: ReturnType<typeof setTimeout> | undefined;

/** The messages changed: the count and its place are read again, and the view stays. */
export function refresh(store: CoreStore) {
  if (refreshing !== undefined) return;
  refreshing = setTimeout(async () => {
    refreshing = undefined;
    const now = find.get();
    if (!now?.text || now.looking) return;
    const mine = asks;
    const hits = await hitsOf(store, now);
    const held = find.get();
    if (mine !== asks || !held) return;
    const at = held.at !== null && hits.includes(held.at) ? held.at : (hits[0] ?? null);
    change({ hits, at });
  }, REFRESH_MS);
}
