// The effort as a slider with one stop for each level of the model. The level shown follows the
// pointer. It is chosen once: when the pointer lifts, or when the keys rest.
import { type CSSProperties, useEffect, useEffectEvent, useState } from 'react';
import type { Effort } from '../../core/types';
import { EFFORT_LABEL } from './effort';

const KEYS_REST_MS = 400;
const KNOB_PX = 28;

/**
 * The level on screen, for the slider and for the name over it. `of` says what the level is for,
 * the chat and its model: a level chosen for one is never sent for another. `onTake` is `false` when
 * the level was refused.
 */
export function useLevel(of: string, effort: Effort, onTake: (level: Effort) => Promise<boolean>) {
  /** Under the pointer, or chosen with the keys, which send it when they rest. */
  const [hand, setHand] = useState<{ level: Effort; rests: boolean } | null>(null);
  /** Sent, until the core shows it. */
  const [sent, setSent] = useState<Effort | null>(null);
  const [seen, setSeen] = useState({ of, effort });
  if (seen.of !== of || seen.effort !== effort) {
    setSeen({ of, effort });
    setSent(null);
    if (seen.of !== of) setHand(null);
  }

  const take = async (level: Effort) => {
    setHand(null);
    if (level === (sent ?? effort)) return;
    setSent(level);
    if (!(await onTake(level))) setSent((now) => (now === level ? null : now));
  };
  /** Sends what the keys chose, and lets go of what the pointer holds. */
  const settle = () => {
    if (hand?.rests) void take(hand.level);
    else setHand(null);
  };

  const rested = useEffectEvent(settle);
  useEffect(() => {
    if (!hand?.rests) return;
    const rest = setTimeout(rested, KEYS_REST_MS);
    return () => clearTimeout(rest);
  }, [hand]);
  // What the keys chose is not lost when the drop-down closes before they rest.
  useEffect(() => () => rested(), []);

  return {
    level: hand?.level ?? sent ?? effort,
    hold: (level: Effort) => setHand({ level, rests: false }),
    drop: () => setHand(null),
    take,
    chooseByKey: (level: Effort) => setHand({ level, rests: true }),
    settle,
  };
}

interface Props {
  levels: Effort[];
  at: ReturnType<typeof useLevel>;
  onEnter(): void;
}

export function EffortSlider({ levels, at, onEnter }: Props) {
  const index = levels.indexOf(at.level);
  const last = levels.length - 1;
  /** A chat can hold a level that its model does not have: then there is no knob. */
  const listed = index >= 0;
  const nearest = (stop: number) => levels[Math.max(0, Math.min(last, stop))]!;

  const under = (event: React.PointerEvent) => {
    const box = event.currentTarget.getBoundingClientRect();
    const step = (box.width - KNOB_PX) / last;
    return nearest(Math.round((event.clientX - box.left - KNOB_PX / 2) / step));
  };
  const held = (event: React.PointerEvent) => event.currentTarget.hasPointerCapture(event.pointerId);

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === 'Enter') {
      event.preventDefault();
      return onEnter();
    }
    const to = {
      ArrowLeft: index - 1,
      ArrowDown: index - 1,
      ArrowRight: index + 1,
      ArrowUp: index + 1,
      Home: 0,
      End: last,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    at.chooseByKey(nearest(to));
  };

  return (
    <div
      className="eff"
      data-section="effort"
      role="slider"
      tabIndex={0}
      aria-label="Effort"
      aria-valuemin={0}
      aria-valuemax={last}
      aria-valuenow={Math.max(0, index)}
      aria-valuetext={EFFORT_LABEL[at.level]}
      style={{ '--knob': `${KNOB_PX}px`, '--at': index / last } as CSSProperties}
      onKeyDown={onKeyDown}
      onPointerDown={(e) => {
        if (e.button) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        // The keys go on from where the pointer leaves it.
        e.currentTarget.focus();
        at.hold(under(e));
      }}
      onPointerMove={(e) => held(e) && at.hold(under(e))}
      onPointerUp={(e) => held(e) && void at.take(under(e))}
      onPointerCancel={at.drop}
    >
      <span className="eff-track">
        {listed && <span className="eff-fill" />}
      </span>
      {levels.map((level, i) => (
        <i
          key={level}
          data-on={i < index || undefined}
          style={{ '--i': i / last } as CSSProperties}
        />
      ))}
      {listed && <span className="eff-knob" />}
    </div>
  );
}
