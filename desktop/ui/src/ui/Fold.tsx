// What opens in place closes in place: a fold of the transcript or of the composer.
// docs/design.md, "Motion".
import { type ReactNode, type RefObject, useLayoutEffect, useRef, useState } from 'react';
import { FOLD_MS, grow, play, useLeave } from './motion';

interface Props {
  open: boolean;
  children: ReactNode;
  className?: string;
  /** The time of the fold: 220 ms in the transcript, 200 in the composer. */
  ms?: number;
  ref?: RefObject<HTMLDivElement | null>;
}

const SHOW: Keyframe[] = [{ opacity: 0 }, { opacity: 1 }];
const HIDE: Keyframe[] = [{ opacity: 1 }, { opacity: 0 }];

/** Moves only when it opens or closes while it is drawn: a row that comes back into view is as it
    was. */
export function Fold({ open, ms = FOLD_MS, ...rest }: Props) {
  const [first] = useState(open);
  const [moves, setMoves] = useState(false);
  if (!moves && open !== first) setMoves(true);
  return open ? <Folded moves={moves} ms={ms} {...rest} /> : null;
}

export function Folded({ moves, ms, children, className, ref }: Omit<Props, 'open'> & { moves: boolean; ms: number }) {
  const own = useRef<HTMLDivElement>(null);
  const leaving = useLeave({ frames: HIDE, ms, fold: true }, () => true, ref ?? own);
  useLayoutEffect(() => {
    if (!moves) return;
    const node = (ref ?? own).current!;
    grow(node, ms);
    play(node, SHOW, ms);
    // Only as it opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return (
    <div className={className} ref={leaving}>
      {children}
    </div>
  );
}

/**
 * One of a list that grows and shrinks: each new one folds in, and each that goes folds out. Those
 * that were there when the list was first drawn stand still.
 */
export function useNew(keys: readonly string[]) {
  const [first] = useState(() => new Set(keys));
  return (key: string) => !first.has(key);
}
