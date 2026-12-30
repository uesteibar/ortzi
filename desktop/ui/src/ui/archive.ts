// Archive with Undo, and the toast that offers it. docs/design.md, "Archive and read state".
import type { CoreStore } from '../core/store';
import { botOf, sessionRow } from './roster';
import { value } from './screen';

const TOAST_MS = 5000;
const LEAVE_MS = 180;
const ARRIVE_MS = 240;
const EASE_OUT = 'cubic-bezier(.22, 1, .36, 1)';
const ROW = '.srow[data-session]';

/** "Archived" and the title, with Undo. Or only why something was not done. */
export interface Toast {
  label: string;
  title?: string;
}

export const toast = value<Toast | null>(null);
let hiding: ReturnType<typeof setTimeout> | undefined;

export function showToast(next: Toast) {
  clearTimeout(hiding);
  toast.set(next);
  hiding = setTimeout(() => toast.set(null), TOAST_MS);
}

/** What he archived in this visit. Undo takes the last one. */
const archived: { conversationId: string; wasOpen: boolean }[] = [];
const leaving = new Set<string>();
/** Restored rows that have not been drawn yet. */
const returning = new Set<string>();

const reducedMotion = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/** The ref of a row's box. A restored row comes into view and rises in. */
export function arrive(box: HTMLElement | null, conversationId: string) {
  if (!box || !returning.delete(conversationId)) return;
  box.scrollIntoView({ block: 'nearest' });
  if (reducedMotion()) return;
  box.animate(
    [
      { opacity: 0, transform: 'translateY(6px)' },
      { opacity: 1, transform: 'none' },
    ],
    { duration: ARRIVE_MS, easing: EASE_OUT },
  );
}

const inPinned = (row: HTMLElement) => row.hasAttribute('data-pinned');

/** A pinned session has two rows: the focused one, else the one in its project. */
function rowElement(conversationId: string) {
  const rows = [...document.querySelectorAll<HTMLElement>(ROW)].filter(
    (row) => row.dataset.session === conversationId,
  );
  return (
    rows.find((row) => row === document.activeElement) ??
    rows.find((row) => !inPinned(row)) ??
    rows[0]
  );
}

/** The next row of the same list that he can see, else the one before. */
function neighbour(row: HTMLElement) {
  const rows = [...document.querySelectorAll<HTMLElement>(ROW)].filter(
    (other) => inPinned(other) === inPinned(row) && other.getClientRects().length > 0,
  );
  const at = rows.indexOf(row);
  return rows[at + 1] ?? rows[at - 1];
}

/** The row closes its own gap before it goes. */
function collapse(wrapper: Element | null | undefined) {
  if (!(wrapper instanceof HTMLElement) || document.visibilityState !== 'visible') return;
  if (reducedMotion()) return;
  wrapper.style.overflow = 'hidden';
  return wrapper.animate(
    [
      { height: `${wrapper.offsetHeight}px`, opacity: 1 },
      { height: '0px', opacity: 0 },
    ],
    { duration: LEAVE_MS, easing: EASE_OUT, fill: 'forwards' },
  );
}

export async function archiveSession(store: CoreStore, conversationId: string) {
  const session = sessionRow(store.getState().roster, conversationId);
  if (!session || leaving.has(conversationId)) return;
  if (!session.archive.allowed) {
    return showToast({ label: session.archive.reason ?? 'It cannot be archived' });
  }
  leaving.add(conversationId);
  const row = rowElement(conversationId);
  const next = row && document.activeElement === row ? neighbour(row) : undefined;
  const animation = collapse(row?.parentElement);
  await animation?.finished;

  const { roster, openId } = store.getState();
  const botChat = botOf(roster, conversationId)?.chat.conversationId;
  const taken = await store.send({ method: 'archive', params: { conversationId } });
  leaving.delete(conversationId);
  if (!taken) return animation?.cancel();

  const wasOpen = openId === conversationId;
  archived.push({ conversationId, wasOpen });
  // An archived session does not stay open.
  if (wasOpen && botChat) store.open(botChat);
  next?.focus();
  showToast({ label: 'Archived', title: session.title });
}

export const canUndoArchive = () => archived.length > 0;

async function restore(store: CoreStore) {
  const last = archived.pop();
  if (!last) return;
  clearTimeout(hiding);
  toast.set(null);
  const { conversationId, wasOpen } = last;
  // Set before the call: the row can be drawn before the answer is here.
  if (!wasOpen) returning.add(conversationId);
  const taken = await store.send({ method: 'restore', params: { conversationId } });
  if (!taken) returning.delete(conversationId);
  else if (wasOpen) store.open(conversationId);
}

/** ⌘Z. `false` when the key belongs to the text field he is in. */
export function undoArchive(store: CoreStore): boolean {
  const inField = !!document.activeElement?.matches('input, textarea, [contenteditable="true"]');
  // In a field, the key is the field's own unless the offer of Undo is on screen.
  if (!archived.length || (inField && !toast.get()?.title)) return false;
  void restore(store);
  return true;
}
