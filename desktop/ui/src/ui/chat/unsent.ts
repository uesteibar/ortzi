// What a message that did not go can still do: go again, go away, or go back into the composer.
import type { CoreStore } from '../../core/store';
import type { Attachment, Call, Fitting, TakenBack } from '../../core/types';
import { showToast } from '../archive';
import { attached, sizeOf, type Held } from './attached';
import { drafts } from './drafts';

const say = (label: string) => showToast({ label });

async function tell(store: CoreStore, call: Call) {
  const answer = await store.attempt(call);
  if ('reason' in answer) say(answer.reason);
}

export const sendAgain = (store: CoreStore, conversationId: string, itemId: string) =>
  tell(store, { method: 'retry', params: { conversationId, itemId } });

export const discard = (store: CoreStore, conversationId: string, itemId: string) =>
  tell(store, { method: 'discard', params: { conversationId, itemId } });

/** Its words go after what is typed there, on a line of their own. */
function intoComposer(textKey: string, text: string, files: readonly Held[]) {
  const typed = drafts.get(textKey);
  const words = [typed, text].filter(Boolean).join('\n');
  if (words) drafts.set(textKey, words);
  attached.put(textKey, files);
  document.querySelector<HTMLTextAreaElement>('[data-composer]')?.focus();
}

const held = ({ name, mimeType, dataBase64 }: Attachment): Held => {
  const padding = dataBase64.length - dataBase64.replace(/=+$/, '').length;
  const sizeBytes = Math.floor((dataBase64.length * 3) / 4) - padding;
  return { name, mimeType, sizeBytes, base64: dataBase64 };
};

/** "Edit" of a message that has its bubble. */
export async function edit(store: CoreStore, conversationId: string, itemId: string) {
  const filesInComposer = attached.list(conversationId).length;
  const params = { conversationId, itemId, filesInComposer };
  const answer = await store.attempt<TakenBack>({ method: 'takeBack', params });
  if ('reason' in answer) return say(answer.reason);
  intoComposer(conversationId, answer.result.text, answer.result.files.map(held));
}

/** "Edit" of a message that the app still holds. Gives whether its row may go. */
export async function editHeld(
  store: CoreStore,
  textKey: string,
  text: string,
  files: readonly Held[],
) {
  const params = { held: attached.list(textKey).map(sizeOf), added: files.map(sizeOf) };
  const answer = await store.attempt<Fitting>({ method: 'fitFiles', params });
  if ('reason' in answer) {
    say(answer.reason);
    return false;
  }
  if (answer.result.refusal) {
    say(answer.result.refusal);
    return false;
  }
  intoComposer(textKey, text, files);
  return true;
}
