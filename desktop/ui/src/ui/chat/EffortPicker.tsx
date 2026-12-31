// The popover of the effort chip: the levels that the model in use has.
import { Check } from 'lucide-react';
import type { Effort } from '../../core/types';
import { ChipMenu } from './ChipMenu';
import { EFFORT_LABEL } from './effort';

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
  return (
    <ChipMenu
      anchor={anchor}
      kind="effort"
      name="Effort"
      heading={`Effort · ${model}`}
      onClose={onClose}
    >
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
    </ChipMenu>
  );
}
