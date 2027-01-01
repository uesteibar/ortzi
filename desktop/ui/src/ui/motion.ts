// What moves asks here whether it may. docs/design.md, "Motion".
import { type RefObject, useCallback, useLayoutEffect, useRef, useSyncExternalStore } from 'react';

export const EASE_OUT = 'cubic-bezier(.22, 1, .36, 1)';

/** `--t1`: what leaves, and a swap of icons. */
export const T1_MS = 120;
/** `--t2`: what comes or closes in the composer and the chat. */
export const T2_MS = 200;
/** A fold of the transcript, as the request card and the steps. */
export const FOLD_MS = 220;

const query = () => window.matchMedia('(prefers-reduced-motion: reduce)');

export const reducedMotion = () => query().matches;

function subscribe(listener: () => void) {
  const asked = query();
  asked.addEventListener('change', listener);
  return () => asked.removeEventListener('change', listener);
}

export const useReducedMotion = () => useSyncExternalStore(subscribe, reducedMotion);

interface Timing {
  id?: string;
  delay?: number;
  fill?: FillMode;
  easing?: string;
}

/** Plays `frames` on `node`, unless he asked for less motion. */
export function play(node: Element, frames: Keyframe[], ms: number, timing: Timing = {}) {
  if (reducedMotion()) return undefined;
  return node.animate(frames, { duration: ms, easing: EASE_OUT, fill: 'backwards', ...timing });
}

/**
 * Opens `node` from no height to its own, so that what is below moves with it. A second change
 * goes on from the height that it has then.
 */
export function grow(node: HTMLElement, ms: number, delay = 0) {
  if (reducedMotion()) return undefined;
  const from = stopFold(node);
  // Not its box on the screen: a scale that moves it would make that smaller than its room.
  const full = parseFloat(getComputedStyle(node).height);
  const frames = [folded(node, from), { ...box(node), height: `${full}px`, overflow: 'hidden' }];
  return node.animate(frames, { id: FOLD, duration: ms, delay, easing: EASE_OUT, fill: 'backwards' });
}

/**
 * Runs `then` now and at each frame while a fold in `node` moves, so that what hangs on its room
 * (a scroll that brings it into view) follows it. Returns what stops it.
 */
export function whileFolds(node: Element, then: () => void) {
  let frame = 0;
  const folds = () =>
    node.getAnimations({ subtree: true }).some((one) => one.id === FOLD && one.playState === 'running');
  const tick = () => {
    then();
    frame = folds() ? requestAnimationFrame(tick) : 0;
  };
  tick();
  return () => cancelAnimationFrame(frame);
}

/** Closes `node` to no height. It is for the caller to take it away at the end. */
export function shrink(node: HTMLElement, ms: number) {
  if (reducedMotion()) return undefined;
  const from = stopFold(node) ?? node.getBoundingClientRect().height;
  const frames = [{ ...box(node), height: `${from}px`, overflow: 'hidden' }, folded(node)];
  return node.animate(frames, { id: FOLD, duration: ms, easing: EASE_OUT, fill: 'forwards' });
}

/** What gives an element its room besides its height. */
function box(node: HTMLElement): Keyframe {
  const { minHeight, paddingTop, paddingBottom, marginTop, marginBottom } = getComputedStyle(node);
  return { minHeight, paddingTop, paddingBottom, marginTop, marginBottom };
}

/** `node` with no room, the gap of its list included; or as tall as `height`, as it was. */
function folded(node: HTMLElement, height?: number): Keyframe {
  if (height !== undefined) return { ...box(node), height: `${height}px`, overflow: 'hidden' };
  const list = node.parentElement && getComputedStyle(node.parentElement);
  const gap = list && /flex|grid/.test(list.display) ? parseFloat(list.rowGap) || 0 : 0;
  const next = node.nextElementSibling !== null;
  return {
    height: '0px',
    minHeight: '0px',
    paddingTop: '0px',
    paddingBottom: '0px',
    marginTop: !next && node.previousElementSibling ? `${-gap}px` : '0px',
    marginBottom: next ? `${-gap}px` : '0px',
    overflow: 'hidden',
  };
}

const FOLD = 'fold';

/** Stops a fold that runs, and says the height that it had. */
function stopFold(node: HTMLElement) {
  const running = node.getAnimations().find((one) => one.id === FOLD);
  if (!running) return undefined;
  const height = node.getBoundingClientRect().height;
  running.cancel();
  return height;
}

/** The old icon leaves as the new one comes, in the same place. */
export const SWAP_IN: Keyframe[] = [
  { opacity: 0, transform: 'scale(.7)' },
  { opacity: 1, transform: 'none' },
];
export const SWAP_OUT: Keyframe[] = [
  { opacity: 1, transform: 'none' },
  { opacity: 0, transform: 'scale(.7)' },
];

/** What opens over the rest closes toward what opened it. */
export const DROP: Keyframe[] = [
  { opacity: 1, transform: 'none' },
  { opacity: 0, transform: 'scale(.98)' },
];
/** A toast goes down as it came up. */
export const SINK: Keyframe[] = [
  { opacity: 1, transform: 'none' },
  { opacity: 0, transform: 'translateY(6px)' },
];

/** `frames` can be made from the element as it is when it goes. */
export type Leave = { frames: Keyframe[] | ((node: HTMLElement) => Keyframe[]); ms: number; fold?: boolean };

export const DROPS: Leave = { frames: DROP, ms: T1_MS };
export const SINKS: Leave = { frames: SINK, ms: 160 };

/**
 * When `node` is taken away, a copy of it stays where it stood and plays `leave`, then goes. The
 * copy takes no press, no focus and no reading, so nothing waits for it. With `fold` it also
 * gives its room back.
 */
export function leaveFrom(node: HTMLElement, { frames, ms, fold: folds }: Leave) {
  const { parentNode: parent, nextSibling: next } = node;
  if (reducedMotion() || !parent || document.visibilityState !== 'visible') return;
  const copy = node.cloneNode(true) as HTMLElement;
  copy.inert = true;
  copy.setAttribute('aria-hidden', 'true');
  copy.dataset.leaving = '';
  for (const named of [copy, ...copy.querySelectorAll('[id]')]) named.removeAttribute('id');
  copy.style.pointerEvents = 'none';
  // It goes on from where it is, when it was still coming.
  copy.style.opacity = getComputedStyle(node).opacity;
  // Only an element that did leave the page, before the next frame is drawn.
  queueMicrotask(() => {
    if (node.isConnected || !parent.isConnected) return;
    parent.insertBefore(copy, next?.parentNode === parent ? next : null);
    const made = typeof frames === 'function' ? frames(copy) : frames;
    const motions = [copy.animate(made, { duration: ms, easing: EASE_OUT, fill: 'forwards' })];
    if (folds) motions.push(shrink(copy, ms)!);
    const gone = () => copy.remove();
    void Promise.all(motions.map((motion) => motion.finished)).then(gone, gone);
  });
}

/**
 * A ref for an element that plays `leave` when it is taken away, while `when()` says yes. React
 * calls the cleanup of a ref before it takes the element out of the page. `ref`, when given, is
 * kept up to date too.
 */
export function useLeave<T extends HTMLElement>(
  leave: Leave,
  when: () => boolean = () => true,
  ref?: RefObject<T | null>,
) {
  const latest = useRef({ leave, when });
  useLayoutEffect(() => {
    latest.current = { leave, when };
  });
  return useCallback(
    (node: T | null) => {
      if (ref) ref.current = node;
      if (!node) return;
      return () => {
        if (ref) ref.current = null;
        if (latest.current.when()) leaveFrom(node, latest.current.leave);
      };
    },
    [ref],
  );
}
