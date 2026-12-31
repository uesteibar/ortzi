// Moving in the lists: J K and ↑ ↓ move, ← → change column, and on a project header ← collapses
// and → opens. Enter is the click of the button.
import { getPrefs } from './prefs';

const ROW = '[data-row]';
const SCOPE = '.npanel, [data-column]';
const LETTERS: Record<string, string> = { j: 'ArrowDown', k: 'ArrowUp' };

const shown = (element: HTMLElement) =>
  element.getClientRects().length > 0 && !element.closest('[inert]');

/** The selected row of a column, else its first. */
function inColumn(name: string): HTMLElement | null {
  const column = document.querySelector<HTMLElement>(`[data-column="${name}"]:not([inert])`);
  if (!column) return null;
  return (
    column.querySelector<HTMLElement>(`${ROW}[aria-current]`) ?? column.querySelector<HTMLElement>(ROW)
  );
}

function otherColumn(scope: HTMLElement, key: string): HTMLElement | null {
  // The arrows follow what is on screen: the sessions stand between the bots and the chat.
  const inwards = getPrefs().side === 'left' ? 'ArrowRight' : 'ArrowLeft';
  const want = key === inwards ? 'sessions' : 'bots';
  return !scope.dataset.column || scope.dataset.column === want ? null : inColumn(want);
}

/** `true` when the key moved, or folded, something. */
export function listKey(event: KeyboardEvent): boolean {
  const { target } = event;
  if (!(target instanceof HTMLElement)) return false;
  const bare = !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey;
  const letter = bare ? LETTERS[event.key.toLowerCase()] : undefined;
  const key = letter ?? event.key;
  if (!key.startsWith('Arrow')) return false;
  const sideways = key === 'ArrowLeft' || key === 'ArrowRight';
  const done = (next: HTMLElement | null | undefined) => {
    if (!next) return false;
    event.preventDefault();
    next.focus();
    return true;
  };

  // With nothing focused, J and K enter the list.
  if (letter && target === document.body) return done(inColumn('sessions') ?? inColumn('bots'));

  if (sideways && target.matches('.gh')) {
    event.preventDefault();
    if (target.getAttribute('aria-expanded') !== String(key === 'ArrowRight')) target.click();
    return true;
  }

  const filter = !letter && target.matches('[data-filter]');
  if (!target.matches(ROW) && !(filter && key === 'ArrowDown')) return false;
  const scope = target.closest<HTMLElement>(SCOPE);
  if (!scope) return false;

  if (sideways) return done(otherColumn(scope, key));
  const rows = [...scope.querySelectorAll<HTMLElement>(ROW)].filter(shown);
  // From the filter: the first session, or the first header when all are collapsed.
  if (filter) {
    return done(
      rows.find((r) => r.matches('.srow:not(.bcrow)')) ?? rows.find((r) => r.matches('.gh')),
    );
  }
  return done(rows[rows.indexOf(target) + (key === 'ArrowDown' ? 1 : -1)]);
}
