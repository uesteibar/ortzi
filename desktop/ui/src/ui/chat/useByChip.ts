// A popover of a chip of the composer: above the chip or below it, where there is more room.
import { useLayoutEffect, useRef } from 'react';

const HEADER_PX = 56;
const GAP_PX = 6;
const EDGE_PX = 8;

/** Gives the ref of the popover, which it places. It stays on the side that it opened on. */
export function useByChip(chip: HTMLElement) {
  const popover = useRef<HTMLDivElement>(null);
  const side = useRef<'above' | 'below'>(undefined);
  useLayoutEffect(() => {
    const node = popover.current!;
    const at = chip.getBoundingClientRect();
    const under = window.innerHeight - at.bottom;
    side.current ??= at.top - HEADER_PX > under ? 'above' : 'below';
    const above = side.current === 'above';
    const taken = (above ? window.innerHeight - at.top + HEADER_PX : at.bottom) + GAP_PX + EDGE_PX;
    node.style.maxHeight = `calc(100vh - ${taken}px)`;
    node.style.left = `${Math.max(12, Math.min(at.left, window.innerWidth - node.offsetWidth - 12))}px`;
    node.style.top = above ? '' : `${at.bottom + GAP_PX}px`;
    node.style.bottom = above ? `${window.innerHeight - at.top + GAP_PX}px` : '';
    node.style.transformOrigin = above ? '0 100%' : '0 0';
  });
  return popover;
}
