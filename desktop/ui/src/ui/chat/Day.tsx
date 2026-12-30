// The day above the first message of each day. It is a row of its own in the list, so that no row
// of a message changes its height when the day moves up to older rows.
import { memo } from 'react';
import { dayName } from '../format';
import { useNow } from '../useNow';

/** `timeMs` is null for what he sent just now and is no message yet. */
export const Day = memo(function Day({ timeMs }: { timeMs: number | null }) {
  const name = useNow((now) => dayName(timeMs ?? now, now));
  return <p className="day">{name}</p>;
});
