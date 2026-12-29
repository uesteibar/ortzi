// Arrows in the lists: ↑ ↓ move, ← → change column, and on a project header ← collapses
// and → opens. Enter is the click of the button.
const ROW = '[data-row]';
const SCOPE = '.npanel, [data-column]';

const shown = (element: HTMLElement) =>
  element.getClientRects().length > 0 && !element.closest('[inert]');

function otherColumn(scope: HTMLElement, key: string): HTMLElement | null {
  const want = key === 'ArrowRight' ? 'sessions' : 'bots';
  if (!scope.dataset.column || scope.dataset.column === want) return null;
  const column = document.querySelector<HTMLElement>(`[data-column="${want}"]:not([inert])`);
  if (!column) return null;
  return (
    column.querySelector<HTMLElement>(`${ROW}[aria-current]`) ?? column.querySelector<HTMLElement>(ROW)
  );
}

export function listKey(event: KeyboardEvent) {
  const { key, target } = event;
  if (!key.startsWith('Arrow') || !(target instanceof HTMLElement)) return;
  const sideways = key === 'ArrowLeft' || key === 'ArrowRight';

  if (sideways && target.matches('.gh')) {
    event.preventDefault();
    if (target.getAttribute('aria-expanded') !== String(key === 'ArrowRight')) target.click();
    return;
  }

  const filter = target.matches('[data-filter]');
  if (!target.matches(ROW) && !(filter && key === 'ArrowDown')) return;
  const scope = target.closest<HTMLElement>(SCOPE);
  if (!scope) return;

  let next: HTMLElement | null | undefined;
  if (sideways) next = otherColumn(scope, key);
  else {
    const rows = [...scope.querySelectorAll<HTMLElement>(ROW)].filter(shown);
    // From the filter: the first session, or the first header when all are collapsed.
    if (filter) {
      next = rows.find((r) => r.matches('.srow:not(.bcrow)')) ?? rows.find((r) => r.matches('.gh'));
    } else next = rows[rows.indexOf(target) + (key === 'ArrowDown' ? 1 : -1)];
  }
  if (!next) return;
  event.preventDefault();
  next.focus();
}
