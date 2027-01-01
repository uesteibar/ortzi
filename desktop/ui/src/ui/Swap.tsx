// An icon that changes: the old one shrinks and fades as the new one grows, in the same place.
// docs/design.md, "Motion".
import { type ReactNode, useLayoutEffect, useRef, useState } from 'react';
import { play, SWAP_IN, SWAP_OUT, T1_MS, useLeave } from './motion';

interface Props {
  /** Says which icon it is: a new one swaps. */
  name: string;
  children: ReactNode;
}

function Icon({ children, swaps }: { children: ReactNode; swaps: boolean }) {
  const own = useRef<HTMLSpanElement>(null);
  const leaving = useLeave({ frames: SWAP_OUT, ms: T1_MS }, () => own.current?.parentElement?.isConnected ?? false, own);
  useLayoutEffect(() => {
    if (swaps) play(own.current!, SWAP_IN, T1_MS);
    // Only as it comes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return (
    <span className="swap-i" ref={leaving}>
      {children}
    </span>
  );
}

export function Swap({ name, children }: Props) {
  /** The first icon is there; only a later one swaps. */
  const [first] = useState(name);
  const [swaps, setSwaps] = useState(false);
  if (!swaps && name !== first) setSwaps(true);
  return (
    <span className="swap" aria-hidden="true">
      <Icon key={name} swaps={swaps}>
        {children}
      </Icon>
    </span>
  );
}
