import type { SessionCounts } from '../../core/types';

/**
 * What happens in the sessions of a bot, the strongest thing only: how many need him, else how many
 * are unread, else three dots when they only work. The name of the row says all of it in words.
 */
export function SessionNumber({ sessions: { needsYou, unread, working } }: { sessions: SessionCounts }) {
  if (needsYou || unread) {
    return (
      <span className="num" data-k={needsYou ? 'needs' : 'unread'}>
        {needsYou || unread}
      </span>
    );
  }
  if (!working) return null;
  return (
    <span className="num" data-k="work">
      <i />
      <i />
      <i />
    </span>
  );
}
