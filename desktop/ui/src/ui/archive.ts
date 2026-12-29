// Archive with Undo, and the toast that offers it. docs/design.md, "Archive and read state".
import type { CoreStore } from '../core/store';
import { botOf, sessionRow } from './roster';
import { value } from './screen';

const TOAST_MS = 5000;
const LEAVE_MS = 180;
const EASE_OUT = 'cubic-bezier(.22, 1, .36, 1)';
const ROW = '.srow[data-session]';

/** "Archived" and the title, with Undo. Or only why a row cannot be archived. */
export interface Toast {
  label: string;
  title?: string;
}

export const toast = value<Toast | null>(null);
let hiding: ReturnType<typeof setTimeout> | undefined;

function showToast(next: Toast) {
  clearTimeout(hiding);
  toast.set(next);
  hiding = setTimeout(() => toast.set(null), TOAST_MS);
}

/** What he archived in this visit. Undo takes the last one. */
const archived: { conversationId: string; wasOpen: boolean }[] = [];
const leaving = new Set<string>();

const rowElement = (conversationId: string) =>
  [...document.querySelectorAll<HTMLElement>(ROW)].find(
    (row) => row.dataset.session === conversationId,
  );

/** The next row he can see, else the one before. */
function neighbour(row: HTMLElement) {
  const rows = [...document.querySelectorAll<HTMLElement>(ROW)].filter(
    (other) => other.getClientRects().length > 0,
  );
  const at = rows.indexOf(row);
  return rows[at + 1] ?? rows[at - 1];
}

/** The row closes its own gap before it goes. */
function collapse(wrapper: Element | null | undefined) {
  if (!(wrapper instanceof HTMLElement) || document.visibilityState !== 'visible') return;
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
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

/** `E`. `false` when no session row has the focus, so the key stays a letter. */
export function archiveFocused(store: CoreStore): boolean {
  const id = (document.activeElement as HTMLElement | null)?.dataset.session;
  if (id) void archiveSession(store, id);
  return !!id;
}

async function restore(store: CoreStore) {
  const last = archived.pop();
  if (!last) return;
  clearTimeout(hiding);
  toast.set(null);
  const { conversationId, wasOpen } = last;
  const taken = await store.send({ method: 'restore', params: { conversationId } });
  if (taken && wasOpen) store.open(conversationId);
}

/** ⌘Z. `false` when the key belongs to the text field he is in. */
export function undoArchive(store: CoreStore): boolean {
  const inField = !!document.activeElement?.matches('input, textarea, [contenteditable="true"]');
  if (!archived.length || (inField && !toast.get())) return false;
  void restore(store);
  return true;
}
