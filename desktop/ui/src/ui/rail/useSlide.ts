// A bot that moves up slides to its new place, and the others make room.
import { type RefObject, useLayoutEffect, useRef } from 'react';
import { EASE_OUT, reducedMotion } from '../motion';

const SLIDE_MS = 320;
const SLIDE = 'slide';

/** Where a row is drawn from its place, while it slides. */
const shiftOf = (row: HTMLElement) => new DOMMatrixReadOnly(getComputedStyle(row).transform).m42;

/**
 * `order`: the rows of `list`, as `data-bot` names them. `form`: how they are drawn. In another
 * form every place is another one, and nothing slides there.
 */
export function useSlide(list: RefObject<HTMLElement | null>, order: string, form: string) {
  const was = useRef({ form, tops: new Map<string, number>() });
  useLayoutEffect(() => {
    const { form: before, tops } = was.current;
    const now = new Map<string, number>();
    was.current = { form, tops: now };
    const node = list.current!;
    for (const row of node.querySelectorAll<HTMLElement>('[data-bot]')) {
      const id = row.dataset.bot!;
      const top = row.offsetTop - node.offsetTop;
      now.set(id, top);
      const old = tops.get(id);
      if (old === undefined || old === top) continue;
      // During a slide the row goes on from where it is.
      const sliding = row.getAnimations().find((one) => one.id === SLIDE);
      const from = old + (sliding ? shiftOf(row) : 0) - top;
      sliding?.cancel();
      if (before !== form || reducedMotion()) continue;
      row.animate([{ transform: `translateY(${from}px)` }, { transform: 'none' }], {
        id: SLIDE,
        duration: SLIDE_MS,
        easing: EASE_OUT,
      });
    }
  }, [list, order, form]);
}
