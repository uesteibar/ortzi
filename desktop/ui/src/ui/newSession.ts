// The ways into a draft and out of it. docs/design.md, "New session".
import { draftKey, type CoreStore } from '../core/store';
import type { PlaceRef } from '../core/types';
import { attached } from './chat/attached';
import { drafts } from './chat/drafts';
import { voiceNotes } from './chat/voice';
import { chord } from './keys';

export const composerField = () => document.querySelector<HTMLElement>('[data-composer]');

/** The tooltip of a "+". ⌘N is named where it would open the same place. */
export const newSessionTip = (label: string, here: boolean) =>
  `New session in ${label}${here ? ` (${chord('N')})` : ''}`;

/** ⌘N: the place of what is on screen. */
export function newHere(store: CoreStore) {
  const { draft, conversation } = store.getState();
  if (draft) composerField()?.focus();
  else if (conversation) {
    const { botId, projectId } = conversation;
    void store.startDraft({ botId, projectId });
  }
}

/** The draft moves to another place. What was typed, attached and recorded goes with it. */
export function changePlace(store: CoreStore, from: PlaceRef, to: PlaceRef) {
  const [was, is] = [draftKey(from), draftKey(to)];
  if (was === is) return;
  const text = drafts.get(was);
  if (text) {
    drafts.set(is, text);
    drafts.delete(was);
  }
  attached.move(was, is);
  voiceNotes.move(was, is);
  void store.startDraft(to);
}

/** Whether the draft of that key holds text, a file or a voice note. */
export const draftHolds = (key: string) =>
  !!(
    drafts.get(key)?.trim() ||
    attached.list(key).length ||
    voiceNotes.get(key) ||
    voiceNotes.sent(key).length
  );

/** Esc leaves a draft that holds no text, no file and no voice note. */
export function leaveEmptyDraft(store: CoreStore): boolean {
  const { draft } = store.getState();
  if (!draft) return false;
  if (draftHolds(draftKey(draft.place))) return false;
  store.leaveDraft();
  return true;
}
