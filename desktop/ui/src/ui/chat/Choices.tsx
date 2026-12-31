// A few choices side by side in the composer's drop-down, one of them in use. ← → move over them,
// ↵ or Space takes one.

interface Choice<T> {
  value: T;
  label: string;
  disabled?: boolean;
}

interface Props<T> {
  section: 'effort' | 'approvals';
  label: string;
  choices: Choice<T>[];
  current: T;
  /** The one line under them. */
  why?: string | undefined;
  onTake(value: T): void;
}

export function Choices<T extends string>(props: Props<T>) {
  const { section, label, choices, current, why, onTake } = props;
  /** Where ⇥ and the key of the part arrive: the one in use. */
  const entry = choices.find((c) => c.value === current) ?? choices[0];

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const all = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button:enabled')];
    all[all.indexOf(document.activeElement as HTMLButtonElement) + step]?.focus();
  };

  return (
    <div className="pm-sec" data-section={section}>
      <span className="pm-label" id={`pm-${section}`}>
        {label}
      </span>
      <div
        className="pm-pills"
        role="radiogroup"
        aria-labelledby={`pm-${section}`}
        onKeyDown={onKeyDown}
      >
        {choices.map(({ value, label: name, disabled }) => (
          <button
            type="button"
            role="radio"
            key={value}
            aria-checked={value === current}
            tabIndex={value === entry?.value ? 0 : -1}
            disabled={disabled}
            onClick={() => onTake(value)}
          >
            {name}
          </button>
        ))}
      </div>
      {why && <p className="pm-why">{why}</p>}
    </div>
  );
}
