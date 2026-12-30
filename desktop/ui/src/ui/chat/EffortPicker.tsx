// The popover of the effort chip: the levels that the model in use has. They are a menu, so that
// no letter is a command of the app while it is open.
import { Check } from 'lucide-react';
import { useEffect } from 'react';
import { createPortal } from 'react-dom';
import type { Effort } from '../../core/types';
import { useEscape } from '../useEscape';
import { EFFORT_LABEL } from './effort';
import { useByChip } from './useByChip';

interface Props {
  anchor: HTMLElement;
  /** The name of the model in use. */
  model: string;
  /** What that model has, in the gateway's order. */
  levels: Effort[];
  effort: Effort;
  onUse(level: Effort): void;
  onClose(): void;
}

export function EffortPicker({ anchor, model, levels, effort, onUse, onClose }: Props) {
  const element = useByChip(anchor);
  useEscape(true, onClose);

  const rows = () => [...element.current!.querySelectorAll('button')];
  useEffect(() => {
    const node = element.current!;
    const marked = node.querySelector<HTMLElement>('[aria-checked="true"]');
    (marked ?? node.querySelector('button')!).focus();
  }, [element]);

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
        data-kind="effort"
        ref={element}
        role="dialog"
        aria-label="Effort"
        // A press beside a row must not take the focus, and the keys with it.
        onMouseDown={(e) => e.preventDefault()}
        onKeyDown={onKeyDown}
      >
        <div className="pop-h cut" id="effort-h">
          Effort · {model}
        </div>
        <div role="menu" aria-labelledby="effort-h">
          {levels.map((level) => (
            <button
              type="button"
              tabIndex={-1}
              key={level}
              className="lv"
              role="menuitemradio"
              aria-checked={level === effort}
              onClick={() => {
                onClose();
                onUse(level);
              }}
            >
              <Check size={14} strokeWidth={2} />
              <span>{EFFORT_LABEL[level]}</span>
            </button>
          ))}
        </div>
      </div>
    </>,
    document.body,
  );
}
