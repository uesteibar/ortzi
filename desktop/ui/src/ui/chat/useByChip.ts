// A popover of a chip of the composer: above the chip when there is room, else below it.
import { useLayoutEffect, useRef } from 'react';

const HEADER_PX = 56;

/** Gives the ref of the popover, which it places. */
export function useByChip(chip: HTMLElement) {
  const popover = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const node = popover.current!;
    const at = chip.getBoundingClientRect();
    const above = at.top - node.offsetHeight - 8 > HEADER_PX;
    node.style.left = `${Math.max(12, Math.min(at.left, window.innerWidth - node.offsetWidth - 12))}px`;
    node.style.top = above ? '' : `${at.bottom + 6}px`;
    node.style.bottom = above ? `${window.innerHeight - at.top + 6}px` : '';
    node.style.transformOrigin = above ? '0 100%' : '0 0';
  });
  return popover;
}
