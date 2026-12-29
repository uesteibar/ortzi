// The one status line of a running turn.
import { memo } from 'react';
import type { StatusLine } from '../../core/types';
import { elapsed } from '../format';
import { Mark } from '../Mark';
import { useNow } from '../useNow';

export const Status = memo(function Status({ status }: { status: StatusLine }) {
  const time = useNow((now) => elapsed(status.startedAtMs, now));
  return (
    <div className="status">
      <Mark mark="working" />
      <span>{status.text}</span>
      <span className="el">{time}</span>
    </div>
  );
});
