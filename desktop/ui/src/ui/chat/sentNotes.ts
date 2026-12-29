// The way of a sent voice note: to the core, and from its own row to the message that it becomes.
// The core knows nothing of that row.
import { draftKey, type CoreStore } from '../../core/store';
import type { Conversation, Item, VoiceNote } from '../../core/types';
import { unfold } from '../prefs';
import { drafts } from './drafts';
import { voiceNotes, type Outcome, type SentNote } from './voice';

/** How long the row of a taken note waits for what it became, before it leaves all the same. */
const LAND_MS = 1500;

const isVoice = (item: Item) => item.body.type === 'user' && item.body.voiceSeconds !== null;

/** What a note can turn into: his voice message, a queued message or the receipt of an answer. */
export function heldBy(conversation: Conversation): ReadonlySet<string> {
  const items = conversation.items.filter((i) => isVoice(i) || i.body.type === 'receipt');
  return new Set([...items, ...conversation.queue.messages].map((held) => held.id));
}

const messageOf = (items: readonly Item[], seconds: number, seen: (id: string) => boolean) =>
  items.find((i) => i.body.type === 'user' && i.body.voiceSeconds === seconds && !seen(i.id));

/**
 * The notes that keep their row: a note on its way loses it as soon as its message is there, so
 * that the two are never both on screen.
 */
export function shownNotes(notes: readonly SentNote[], items: readonly Item[]): SentNote[] {
  const taken = new Set<string>();
  return notes.filter((note) => {
    if (note.reason !== null) return true;
    const message = messageOf(items, note.seconds, (id) => note.seen.has(id) || taken.has(id));
    if (message) taken.add(message.id);
    return !message;
  });
}

/**
 * Waits until what the note became is in the conversation: the app's IPC does not keep the order of
 * a push and an answer. Gives the id of the message, when it became one.
 */
export function landed(
  store: CoreStore,
  conversationId: string,
  seconds: number,
  seen: ReadonlySet<string>,
): Promise<string | null> {
  return new Promise((resolve) => {
    let unsubscribe = () => {};
    const done = (item: string | null) => {
      clearTimeout(timer);
      unsubscribe();
      resolve(item);
    };
    const look = () => {
      const { conversation } = store.getState();
      // Off the screen there is no row to hand over.
      if (conversation?.id !== conversationId) return done(null);
      const message = messageOf(conversation.items, seconds, (id) => seen.has(id));
      if (message) done(message.id);
      else if ([...heldBy(conversation)].some((id) => !seen.has(id))) done(null);
    };
    const timer = setTimeout(() => done(null), LAND_MS);
    unsubscribe = store.subscribe(look);
    look();
  });
}

/** The first message of the draft on screen, by text or by voice. */
export async function startSession(store: CoreStore, text: string, voice?: VoiceNote) {
  const { place } = store.getState().draft!;
  const from = draftKey(place);
  const answer = await store.startSession(text, voice, (id) => {
    // What the draft still holds goes to the session.
    const typed = drafts.get(from);
    if (typed) drafts.set(id, typed);
    drafts.delete(from);
    voiceNotes.move(from, id);
  });
  if ('result' in answer) unfold(place.botId, place.projectId);
  return answer;
}

/**
 * How the note of one composer goes to the core: to its conversation, or as the first message of its
 * draft, for which `conversationId` is `null`.
 */
export function voiceRoute(store: CoreStore, conversationId: string | null) {
  const { conversation } = store.getState();
  const here = conversationId !== null && conversation?.id === conversationId;
  const seen = here ? heldBy(conversation) : new Set<string>();

  async function give(voice: VoiceNote): Promise<Outcome> {
    if (conversationId === null) {
      const answer = await startSession(store, '', voice);
      return 'reason' in answer ? answer : { item: null };
    }
    const params = { conversationId, text: '', voice };
    const answer = await store.attempt({ method: 'send', params });
    if ('reason' in answer) return answer;
    return { item: await landed(store, conversationId, voice.seconds, seen) };
  }

  return { seen, give };
}
