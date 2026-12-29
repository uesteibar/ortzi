// The menu of a right click, at the pointer. It closes on Esc, on a press elsewhere, and when the
// focus leaves it.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useEscape } from './useEscape';

export interface At {
  x: number;
  y: number;
}

export interface MenuItem {
  label: string;
  run(): void;
}

const EDGE_PX = 8;

export function Menu({ at, items, onClose }: { at: At; items: MenuItem[]; onClose(): void }) {
  const element = useRef<HTMLDivElement>(null);
  /** Where the focus was, and where it goes back to. */
  const [opener] = useState(() => document.activeElement);

  const back = () => {
    if (opener instanceof HTMLElement) opener.focus();
    onClose();
  };
  useEscape(true, back);

  useLayoutEffect(() => {
    const node = element.current!;
    node.style.left = `${Math.min(at.x, window.innerWidth - node.offsetWidth - EDGE_PX)}px`;
    node.style.top = `${Math.min(at.y, window.innerHeight - node.offsetHeight - EDGE_PX)}px`;
    node.querySelector('button')!.focus();
  }, [at]);

  useEffect(() => {
    const outside = (event: Event) => {
      if (!element.current?.contains(event.target as Node)) onClose();
    };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('wheel', outside, { passive: true });
    window.addEventListener('resize', onClose);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('wheel', outside);
      window.removeEventListener('resize', onClose);
    };
  }, [onClose]);

  const move = (step: number) => {
    const all = [...element.current!.querySelectorAll('button')];
    const from = all.indexOf(document.activeElement as HTMLButtonElement);
    all[(from + step + all.length) % all.length]!.focus();
  };

  return createPortal(
    <div
      className="menu"
      role="menu"
      ref={element}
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
      {items.map((item) => (
        <button
          key={item.label}
          type="button"
          role="menuitem"
          onClick={() => {
            back();
            item.run();
          }}
        >
          {item.label}
        </button>
      ))}
    </div>,
    document.body,
  );
}
