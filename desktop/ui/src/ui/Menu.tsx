// The menu of a right click, at the pointer, and the menu under a word that chooses one of its
// rows. It closes on Esc, on a press elsewhere, and when the focus leaves it.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { DROPS, useLeave } from './motion';
import { useEscape } from './useEscape';

export interface At {
  x: number;
  y: number;
}

export interface MenuItem {
  label: string;
  /** Tells two rows of the same label apart. */
  id?: string;
  /** Drawn before the label. */
  lead?: ReactNode;
  /** A quiet word at the end. */
  note?: string;
  /** Given in a menu that chooses one of its rows. */
  checked?: boolean;
  run(): void;
}

/** The size of an icon before a label. */
export const MENU_ICON_PX = 15;
const EDGE_PX = 8;

interface Props {
  at: At;
  items: MenuItem[];
  onClose(): void;
  /** What the menu hangs under. It stays under it, and its presses are not presses elsewhere. */
  anchor?: HTMLElement;
  heading?: string;
}

export function Menu({ at, items, onClose, anchor, heading }: Props) {
  const element = useRef<HTMLDivElement>(null);
  const leaves = useLeave(DROPS, () => true, element);
  /** Where the focus was, and where it goes back to. */
  const [opener] = useState(() => anchor ?? document.activeElement);

  const back = () => {
    if (opener instanceof HTMLElement) opener.focus();
    onClose();
  };
  useEscape(true, back);

  useLayoutEffect(() => {
    const node = element.current!;
    node.style.left = `${Math.min(at.x, window.innerWidth - node.offsetWidth - EDGE_PX)}px`;
    if (anchor) node.style.maxHeight = `${window.innerHeight - at.y - EDGE_PX}px`;
    node.style.top = `${anchor ? at.y : Math.min(at.y, window.innerHeight - node.offsetHeight - EDGE_PX)}px`;
    (node.querySelector<HTMLElement>('[aria-checked="true"]') ?? node.querySelector('button')!).focus();
  }, [at, anchor]);

  useEffect(() => {
    const outside = (event: Event) => {
      const target = event.target as Node;
      if (!element.current?.contains(target) && !anchor?.contains(target)) onClose();
    };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('wheel', outside, { passive: true });
    window.addEventListener('resize', onClose);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('wheel', outside);
      window.removeEventListener('resize', onClose);
    };
  }, [onClose, anchor]);

  const move = (step: number) => {
    const all = [...element.current!.querySelectorAll('button')];
    const from = all.indexOf(document.activeElement as HTMLButtonElement);
    all[(from + step + all.length) % all.length]!.focus();
  };

  return createPortal(
    <div
      className={anchor ? 'menu choose' : 'menu'}
      role="menu"
      aria-label={heading}
      ref={leaves}
      // A press on an item must not take the focus away before the click is done.
      onMouseDown={(e) => e.preventDefault()}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) onClose();
      }}
      onKeyDown={(e) => {
        if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
        e.preventDefault();
        move(e.key === 'ArrowDown' ? 1 : -1);
      }}
    >
      {heading && (
        <div className="menu-h cut" aria-hidden="true">
          {heading}
        </div>
      )}
      {items.map((item) => (
        <button
          key={item.id ?? item.label}
          type="button"
          role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
          aria-checked={item.checked}
          onClick={() => {
            back();
            item.run();
          }}
        >
          {item.lead}
          <span className="mi-t cut">{item.label}</span>
          {item.note !== undefined && <span className="mi-n">{item.note}</span>}
        </button>
      ))}
    </div>,
    document.body,
  );
}
