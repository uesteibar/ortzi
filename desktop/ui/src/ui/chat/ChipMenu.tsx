// A popover of a chip with a few rows to choose one of. They are a menu, so that no letter is a
// command of the app while it is open.
import { type ReactNode, useEffect } from 'react';
import { createPortal } from 'react-dom';
import { useEscape } from '../useEscape';
import { useByChip } from './useByChip';

interface Props {
  anchor: HTMLElement;
  kind: string;
  /** The name of the popover. */
  name: string;
  heading: string;
  onClose(): void;
  /** The rows, as buttons with `role="menuitemradio"`. */
  children: ReactNode;
}

export function ChipMenu({ anchor, kind, name, heading, onClose, children }: Props) {
  const element = useByChip(anchor);
  useEscape(true, onClose);

  useEffect(() => {
    const node = element.current!;
    const marked = node.querySelector<HTMLElement>('[aria-checked="true"]');
    (marked ?? node.querySelector<HTMLElement>('button:enabled'))?.focus();
  }, [element]);
  const rows = () => [...element.current!.querySelectorAll<HTMLButtonElement>('button:enabled')];

  const onKeyDown = (event: React.KeyboardEvent) => {
    const { key } = event;
    // Nothing behind the popover takes the focus.
    if (key === 'Tab') {
      event.preventDefault();
      return onClose();
    }
    if (key !== 'ArrowDown' && key !== 'ArrowUp') return;
    event.preventDefault();
    const all = rows();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    all[at + (key === 'ArrowDown' ? 1 : -1)]?.focus();
  };

  return createPortal(
    <>
      <div className="scrim" onClick={onClose} />
      <div
        className="pop"
        data-kind={kind}
        ref={element}
        role="dialog"
        aria-label={name}
        // A press beside a row must not take the focus, and the keys with it.
        onMouseDown={(e) => e.preventDefault()}
        onKeyDown={onKeyDown}
      >
        <div className="pop-h cut" id={`${kind}-h`}>
          {heading}
        </div>
        <div role="menu" aria-labelledby={`${kind}-h`}>
          {children}
        </div>
      </div>
    </>,
    document.body,
  );
}
