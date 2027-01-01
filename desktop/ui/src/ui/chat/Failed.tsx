// The line of a turn that failed, where its reply would be, and what the provider said.
// docs/design.md, "A turn that failed".
import { ChevronRight, X } from 'lucide-react';
import type { Item } from '../../core/types';
import { Fold } from '../Fold';
import { resets } from '../format';
import { useNow } from '../useNow';

interface Props {
  body: Extract<Item['body'], { type: 'failed' }>;
  open: boolean;
  toggle(): void;
}

export function Failed({ body, open, toggle }: Props) {
  const { reason, resetsMs, said } = body;
  const when = useNow((now) => (resetsMs === null ? '' : ` · resets ${resets(resetsMs, now)}`));
  return (
    <div className="failed">
      <button type="button" className="failed-line" aria-expanded={open} onClick={toggle}>
        <X size={13} />
        <span>
          <span className="failed-bad">Failed</span>
          {` · ${reason}${when}`}
        </span>
        <ChevronRight size={13} />
      </button>
      <Fold open={open} className="failed-said">
        {said}
      </Fold>
    </div>
  );
}
