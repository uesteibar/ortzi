// Where the time of a message stands, which a hover uncovers: at its usual spot while he sees it
// there, else at the nearest edge of what he sees of the message. The rows are placed by transforms,
// where `position: sticky` does not hold, so each time is moved from here.

/** Between the time and an edge that cuts its message. */
const GAP = 8;
/** What floats over the transcript: it is not room for a time. A copy that leaves is not in the way. */
const FLOATS = '[data-find-bar], .down:not([hidden]) button, .slash:not([data-leaving])';

/** How far each time is from its usual spot. */
const moved = new WeakMap<HTMLElement, number>();

export function placeTimes() {
  const view = document.querySelector('[data-transcript]');
  if (!view) return;
  const seen = view.getBoundingClientRect();
  const floats = Array.from(document.querySelectorAll(FLOATS), (n) => n.getBoundingClientRect())
    .filter((f) => f.bottom > seen.top && f.top < seen.bottom);
  for (const at of view.querySelectorAll<HTMLElement>('.row > .at')) {
    const message = at.parentElement!.getBoundingClientRect();
    const drawn = at.getBoundingClientRect();
    const pad = getComputedStyle(at);
    const was = moved.get(at) ?? 0;
    const usual = drawn.top + parseFloat(pad.paddingTop) - was;
    const height = drawn.height - parseFloat(pad.paddingTop) - parseFloat(pad.paddingBottom);
    // Only what crosses the time's column is in its way, and takes the end of the view it is at.
    const over = floats.filter((f) => f.left < drawn.right && f.right > drawn.left);
    let top = seen.top;
    let bottom = seen.bottom;
    for (const f of over) {
      if (f.top - seen.top < seen.bottom - f.bottom) top = Math.max(top, f.bottom);
      else bottom = Math.min(bottom, f.top);
    }
    const last = message.bottom - height;
    // The gap is from an edge that cuts the message: a message that is all in view has none.
    const lowest = message.top < top ? top + GAP : message.top;
    const highest = message.bottom > bottom ? bottom - GAP - height : last;
    const kept = Math.max(Math.min(usual, highest), Math.min(lowest, highest));
    // It never leaves its own message.
    const y = Math.min(Math.max(kept, message.top), Math.max(message.top, last));
    moved.set(at, y - usual);
    at.style.translate = y === usual ? '' : `0 ${y - usual}px`;
    // Where its message has no room beside what floats, there is no time.
    at.style.visibility = over.some((f) => y < f.bottom && y + height > f.top) ? 'hidden' : '';
  }
}
