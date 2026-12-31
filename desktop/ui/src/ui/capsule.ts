// The form and the movement of the sign: one capsule that is wide at work, a dot when unread, a
// circle with "!" when it needs him, and nothing when idle.
//
// The movement is script, not a CSS transition. When a bot moves up, React takes the other rows out
// of the page and puts them back, and a transition that runs in one of them ends there at once.
import type { MarkClass } from './Mark';

/** Px. `dot` is the size of the capsule when unread. */
export interface Form {
  height: number;
  width: number;
  dot: number;
}

/** By the size of the avatar. An avatar of another size has no sign. */
const ON_AVATAR: Record<number, Form> = {
  30: { height: 13, width: 20, dot: 9 },
  36: { height: 14, width: 22, dot: 10 },
  40: { height: 15, width: 24, dot: 11 },
  44: { height: 16, width: 26, dot: 12 },
  48: { height: 17, width: 28, dot: 13 },
};
export const formFor = (size: number): Form | undefined => ON_AVATAR[size];

/** Where there is no avatar. */
export const ALONE: Form = { height: 13, width: 21, dot: 9 };

/** Between the capsule and the picture. */
export const GAP_PX = 2;
/** How far the capsule stands out of the avatar, at the right and below. */
const OUT = { x: 3, y: 2.5 };
/** Idle, the capsule is a point this far inside its right edge. */
const HOME_PX = 3;

/** The centre of the circle of "needs you". Everything is placed from it, and it never moves. */
export const centreOn = (size: number, { height }: Form) => ({
  x: size + OUT.x - height / 2,
  y: size + OUT.y - height / 2,
});
export const centreAlone = { x: ALONE.width - ALONE.height / 2, y: ALONE.height / 2 };

/** The capsule from its centre, or its hole in the picture, which is `gap` larger all round. */
export function capsule(st: MarkClass, { height, width, dot }: Form, gap = 0) {
  if (st === 'none') return { x: height / 2 - HOME_PX, y: 0, width: 0, height: 0, rx: 0 };
  const w = { work: width, unread: dot, needs: height }[st];
  const h = st === 'unread' ? dot : height;
  return {
    x: height / 2 - w - gap,
    y: -h / 2 - gap,
    width: w + 2 * gap,
    height: h + 2 * gap,
    rx: h / 2 + gap,
  };
}

/** The dots of "…" from the left, and the stem of "!". The middle dot is the point of "!". */
export const PARTS = ['left', 'middle', 'right', 'stem'] as const;
export type Part = (typeof PARTS)[number];

/** The drawings of the parts are made for a capsule of this height. */
export const UNIT = 16;

/** Where a part stands, from the centre. */
export function part(name: Part, st: MarkClass, { height, width, dot }: Form) {
  const unit = height / UNIT;
  const shown = (x: number, y: number, scale = '1') => ({ x, y, scale, opacity: 1 });
  const gone = (x: number, scale = '0.3') => ({ x, y: 0, scale, opacity: 0 });
  if (st === 'needs') {
    if (name === 'stem') return shown(0, 0);
    return name === 'middle' ? shown(0, 3.75 * unit, '0.92') : gone(0);
  }
  const middle = {
    work: (height - width) / 2,
    unread: (height - dot) / 2,
    none: height / 2 - HOME_PX,
  }[st];
  if (name === 'stem') return { ...gone(middle, '1 0'), y: st === 'work' ? 3 * unit : 0 };
  const beside = { left: -6, middle: 0, right: 6 }[name];
  return st === 'work' ? shown(middle + beside * unit, 0) : gone(middle);
}

const SIGN_MS = 300;
const SOFT = 'cubic-bezier(.3, .9, .4, 1)';
const BREATH_MS = 1800;
/** The next dot breathes this much later. */
const NEXT_MS = 200;
const BREATH: Keyframe[] = [
  { opacity: 1 },
  { opacity: 0.42, offset: 0.3 },
  { opacity: 1, offset: 0.62 },
  { opacity: 1 },
];

/** An element of the sign, and how it stands in each state. */
export interface Moving {
  element: Element;
  /** Its place among the dots, if it is one. */
  dot?: number;
  rest(st: MarkClass): Record<string, string>;
}

/**
 * Moves the sign from one state to the next in one movement. When a movement still runs, the new
 * one goes on from where it is.
 */
export function move(all: Moving[], from: MarkClass, to: MarkClass, still: boolean) {
  for (const { element, dot, rest } of all) {
    const running = element.getAnimations();
    const end = rest(to);
    let start = rest(from);
    if (running.length) {
      const now = getComputedStyle(element);
      start = Object.fromEntries(Object.keys(end).map((key) => [key, now.getPropertyValue(key)]));
      for (const animation of running) animation.cancel();
    }
    if (still) continue;
    if (from !== to) element.animate([start, end], { duration: SIGN_MS, easing: SOFT });
    if (to === 'work' && dot !== undefined) {
      const delay = (from === to ? 0 : SIGN_MS) + dot * NEXT_MS;
      element.animate(BREATH, { duration: BREATH_MS, iterations: Infinity, delay });
    }
  }
}

export const stop = (all: Moving[]) => {
  for (const { element } of all) for (const running of element.getAnimations()) running.cancel();
};
