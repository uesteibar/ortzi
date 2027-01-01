// The rows that come live move in, inside their slot: the list places the slot, and its transform
// is its own. docs/design.md, "Motion".
import { T1_MS, T2_MS, grow, play, reducedMotion, shrink } from '../motion';

/**
 * How a row comes: his message out of the composer, his message that was a dimmed row until now,
 * the receipt of his answer, the "Worked" or "Failed" line of a turn that ended.
 */
export type Coming = 'sent' | 'landed' | 'receipt' | 'worked';

const OUT_OF_COMPOSER: Keyframe[] = [
  { opacity: 0, transform: 'translateY(8px) scale(.98)', transformOrigin: '100% 100%' },
  { opacity: 1, transform: 'none', transformOrigin: '100% 100%' },
];
const FADE_UP: Keyframe[] = [
  { opacity: 0, transform: 'translateY(6px)' },
  { opacity: 1, transform: 'none' },
];
/** What is said opens first, then shows. */
const LATE_MS = 80;

/**
 * The height that the list gives a slot. While its row opens or closes, the gap to the row above
 * opens or closes with it, so that nothing moves by a gap at the start or at the end.
 */
export function sized(slot: Element, gap: number) {
  const height = slot.getBoundingClientRect().height;
  const full = Number((slot as HTMLElement).dataset.full);
  return full > 0 ? height - gap * (1 - Math.min(1, height / full)) : height;
}

/** `full`: the height of the slot with all of its row. */
function folding(slot: HTMLElement, motion: Animation, full: number) {
  slot.dataset.full = String(full);
  // Not for a motion that another one took over from.
  const done = () => void (motion.playState !== 'idle' && delete slot.dataset.full);
  void motion.finished.then(done, done);
}

/** Opens the room of a row of `slot` to all that it holds now. */
function open(slot: HTMLElement, row: HTMLElement, full: number) {
  row.dataset.holds = String(row.scrollHeight);
  folding(slot, grow(row, T2_MS)!, full);
}

/**
 * A row that gets more while it comes in, as a "Not sent" that the gateway says meanwhile, goes on
 * to its new height.
 */
export function goOn(slot: Element) {
  const row = slot.lastElementChild;
  if (!(slot instanceof HTMLElement) || !(row instanceof HTMLElement) || !slot.dataset.full) return;
  const more = row.scrollHeight - Number(row.dataset.holds);
  if (more > 0) open(slot, row, Number(slot.dataset.full) + more);
}

export function comeIn(slot: HTMLElement, how: Coming) {
  const row = slot.lastElementChild;
  if (reducedMotion() || !(row instanceof HTMLElement)) return;
  if (how === 'landed') {
    for (const part of row.querySelectorAll('.bubble, .fpic, .fchip')) {
      play(part, [{ opacity: 0.65 }, { opacity: 1 }], T2_MS);
    }
    return;
  }
  open(slot as HTMLElement, row, slot.getBoundingClientRect().height);
  if (how === 'sent') play(row, OUT_OF_COMPOSER, T2_MS);
  else if (how === 'receipt') play(row, FADE_UP, T2_MS, { delay: LATE_MS });
  else play(row, [{ opacity: 0 }, { opacity: 1 }], T2_MS, { delay: LATE_MS });
}

/** The status line of a turn that ended fades, and its room closes. */
export function goOut(slot: HTMLElement, done: () => void) {
  const row = slot.lastElementChild;
  if (reducedMotion() || !(row instanceof HTMLElement)) return done();
  play(row, [{ opacity: 1 }, { opacity: 0 }], T1_MS, { fill: 'forwards' });
  const full = slot.getBoundingClientRect().height;
  const closing = shrink(row, T2_MS)!;
  folding(slot, closing, full);
  void closing.finished.then(done, done);
}
