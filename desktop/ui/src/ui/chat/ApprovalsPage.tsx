// The approvals in the composer's drop-down. Which choices there are, what each means and why one
// cannot be taken is the core's to say.
import { Check, ChevronLeft } from 'lucide-react';
import type { Approval, Approvals } from '../../core/types';

const STEPS: Record<string, number> = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 };

interface Props {
  approvals: Approvals;
  onTake(choice: Approval): void;
  onBack(): void;
}

export function ApprovalsPage({ approvals, onTake, onBack }: Props) {
  /** The arrows move over the choices that can be taken, ↵ or Space takes one. */
  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    const step = STEPS[event.key];
    if (!step) return;
    event.preventDefault();
    const all = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button:enabled')];
    all[all.indexOf(document.activeElement as HTMLButtonElement) + step]?.focus();
  };

  return (
    <div className="cpage ca">
      <button type="button" className="ca-h" onClick={onBack}>
        <ChevronLeft size={17} />
        {approvals.title}
      </button>
      <div role="radiogroup" aria-label={approvals.title} onKeyDown={onKeyDown}>
        {approvals.rows.map(({ choice, label, detail, disabled }) => {
          const current = choice === approvals.current;
          return (
            <button
              type="button"
              role="radio"
              className="ca-row"
              key={choice}
              data-section={current ? 'approvals' : undefined}
              aria-label={label}
              aria-describedby={`ca-${choice}`}
              aria-checked={current}
              tabIndex={current ? 0 : -1}
              disabled={disabled}
              onClick={() => onTake(choice)}
            >
              <Check className="pm-check" size={14} strokeWidth={2} />
              <span>
                {label}
                <small id={`ca-${choice}`}>{detail}</small>
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
