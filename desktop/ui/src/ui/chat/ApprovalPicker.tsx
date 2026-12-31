// The popover of the approval chip. The core says its title, its rows and which of them can be
// taken.
import { Check } from 'lucide-react';
import type { Approval, Approvals } from '../../core/types';
import { ChipMenu } from './ChipMenu';

interface Props {
  anchor: HTMLElement;
  approvals: Approvals;
  onUse(choice: Approval): void;
  onClose(): void;
}

export function ApprovalPicker({ anchor, approvals, onUse, onClose }: Props) {
  const { title, current, rows } = approvals;
  return (
    <ChipMenu anchor={anchor} kind="approvals" name={title} heading={title} onClose={onClose}>
      {rows.map(({ choice, label, detail, disabled }) => (
        <button
          type="button"
          tabIndex={-1}
          key={choice}
          className="lv"
          role="menuitemradio"
          aria-checked={choice === current}
          disabled={disabled}
          onClick={() => {
            onClose();
            onUse(choice);
          }}
        >
          <Check size={14} strokeWidth={2} />
          <span className="lv-two">
            <span>{label}</span>
            <span className="lv-d">{detail}</span>
          </span>
        </button>
      ))}
    </ChipMenu>
  );
}
