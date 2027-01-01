// The way of a sent voice note or a message with files: to the core, and from its own row to the
// message that it becomes. The core knows nothing of that row.
import { draftKey, type CoreStore } from '../../core/store';
import type { Attachment, Conversation, Item, VoiceNote } from '../../core/types';
import { unfold } from '../prefs';
import { attached } from './attached';
import { drafts } from './drafts';
import { pictureOf, sentKey } from './FileViews';
import { sentList, type Outcome, type Sent, type SentFiles, type SentVoice } from './sent';
import { voiceNotes } from './voice';

/** How long the row of a taken one waits for what it became, before it leaves all the same. */
const LAND_MS = 1500;

const isHeld = ({ body }: Item) =>
  (body.type === 'user' && (body.voiceSeconds !== null || body.files.length > 0)) ||
  body.type === 'receipt';

/**
 * What a sent one can turn into: his message by voice or with files, a queued message or the
 * receipt of an answer.
 */
export function heldBy(conversation: Conversation): ReadonlySet<string> {
  const items = conversation.items.filter(isHeld);
  return new Set([...items, ...conversation.queue.messages].map((held) => held.id));
}

/** What tells the message of a sent one: the length of a note, or the text and number of files. */
type Match = Pick<SentVoice, 'seconds'> | SentFiles;

/** Whether the item is the message of what he sent. */
const becomes = (sent: Match, { body }: Item) =>
  body.type === 'user' &&
  ('files' in sent
    ? body.files.length === sent.files.length && body.text === sent.text
    : body.voiceSeconds === sent.seconds);

/**
 * What keeps its row: one on its way loses it as soon as its message is there, so that the two are
 * never both on screen.
 */
export function shownNotes<S extends Sent>(list: readonly S[], items: readonly Item[]): S[] {
  const taken = new Set<string>();
  return list.filter((sent) => {
    if (sent.reason !== null) return true;
    const message = items.find(
      (i) => becomes(sent, i) && !sent.seen.has(i.id) && !taken.has(i.id),
    );
    if (message) taken.add(message.id);
    return !message;
  });
}

/**
 * Waits until what was sent is in the conversation: the app's IPC does not keep the order of a push
 * and an answer. Gives the id of the message, when it became one.
 */
export function landed(
  store: CoreStore,
  conversationId: string,
  sent: Match,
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
      const message = conversation.items.find((i) => becomes(sent, i) && !seen.has(i.id));
      if (message) done(message.id);
      else if ([...heldBy(conversation)].some((id) => !seen.has(id))) done(null);
    };
    const timer = setTimeout(() => done(null), LAND_MS);
    unsubscribe = store.subscribe(look);
    look();
  });
}

/** The first message of the draft on screen: typed, by voice or with files. */
export async function startSession(
  store: CoreStore,
  text: string,
  extra: { voice?: VoiceNote; attachments?: Attachment[] } = {},
) {
  const { place } = store.getState().draft!;
  const from = draftKey(place);
  const answer = await store.startSession(text, extra, (id) => {
    // What the draft still holds goes to the session.
    const typed = drafts.get(from);
    if (typed) drafts.set(id, typed);
    drafts.delete(from);
    attached.move(from, id);
    voiceNotes.move(from, id);
  });
  if ('result' in answer) unfold(place.botId, place.projectId);
  return answer;
}

/** What the conversation on screen held before this one is sent. */
function seenIn(store: CoreStore, conversationId: string | null): ReadonlySet<string> {
  const { conversation } = store.getState();
  const here = conversationId !== null && conversation?.id === conversationId;
  return here ? heldBy(conversation) : new Set<string>();
}

/**
 * How the note of one composer goes to the core: to its conversation, or as the first message of its
 * draft, for which `conversationId` is `null`.
 */
export function voiceRoute(store: CoreStore, conversationId: string | null) {
  const seen = seenIn(store, conversationId);

  async function give(voice: VoiceNote): Promise<Outcome> {
    if (conversationId === null) {
      const answer = await startSession(store, '', { voice });
      return 'reason' in answer ? answer : { item: null };
    }
    const params = { conversationId, text: '', voice };
    const answer = await store.attempt({ method: 'send', params });
    if ('reason' in answer) return answer;
    return { item: await landed(store, conversationId, voice, seen) };
  }

  return { seen, give };
}

/** The same way for a message with files. */
export function filesRoute(store: CoreStore, conversationId: string | null) {
  const seen = seenIn(store, conversationId);

  async function give(sent: Sent): Promise<Outcome> {
    const { text, files } = sent as Sent<SentFiles>;
    // The message shows this content until the core's is read, so that it does not blink.
    for (const file of files) {
      const picture = pictureOf(file);
      if (picture) store.pictures.put(sentKey(file), picture);
    }
    const attachments = files.map((f) => ({
      name: f.name,
      mimeType: f.mimeType,
      dataBase64: f.base64!,
    }));
    if (conversationId === null) {
      const answer = await startSession(store, text, { attachments });
      return 'reason' in answer ? answer : { item: null };
    }
    const params = { conversationId, text, attachments };
    const answer = await store.attempt({ method: 'send', params });
    if ('reason' in answer) return answer;
    return { item: await landed(store, conversationId, { text, files }, seen) };
  }

  return { seen, give };
}

/** "Try again" of a refused row. */
export function retrySent(
  store: CoreStore,
  textKey: string,
  conversationId: string | null,
  sent: Sent,
) {
  if ('files' in sent) {
    const { seen, give } = filesRoute(store, conversationId);
    return sentList.retry(textKey, sent.id, seen, give);
  }
  const { seen, give } = voiceRoute(store, conversationId);
  return voiceNotes.retry(textKey, sent.id, seen, give);
}
