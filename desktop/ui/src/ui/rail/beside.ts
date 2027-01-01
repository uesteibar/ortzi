import { getPrefs } from '../prefs';

const GAP_PX = 12;

/** Beside `anchor`, towards the chat: at its right with the sidebar at the left, else at its left. */
export function beside(node: HTMLElement, anchor: DOMRect) {
  const right = getPrefs().side === 'right';
  node.style.left = right ? 'auto' : `${anchor.right + GAP_PX}px`;
  node.style.right = right ? `${window.innerWidth - anchor.left + GAP_PX}px` : 'auto';
  // It closes toward what it stands beside.
  node.style.transformOrigin = right ? '100% 0' : '0 0';
}
