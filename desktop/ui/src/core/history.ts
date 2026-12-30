// The places he was in during this visit, to go back and forward between, as in a browser. It is
// view state: a restart, a sign-out and another gateway start an empty one.
import type { PlaceRef } from './types';

/** An open conversation, or the new session of a place. */
export type Visit = { conversationId: string } | { draft: PlaceRef };

export const draftKey = ({ botId, projectId }: PlaceRef) => `new|${botId}|${projectId ?? ''}`;

const id = (visit: Visit) => ('draft' in visit ? draftKey(visit.draft) : visit.conversationId);

interface Asks {
  /** The roster still has the conversation, or the place of the draft. */
  exists(visit: Visit): boolean;
  /** Something is written, attached or recorded in the draft. Without it, it is not a place. */
  holds(place: PlaceRef): boolean;
}

export function createHistory({ exists, holds }: Asks) {
  let visits: Visit[] = [];
  /** Where he is in `visits`. */
  let at = -1;

  const empty = (visit: Visit | undefined) => !!visit && 'draft' in visit && !holds(visit.draft);
  const same = (a: Visit | undefined, b: Visit) => !!a && id(a) === id(b);

  /** The nearest place in that direction that he can be taken to. */
  function find(direction: -1 | 1) {
    const here = visits[at];
    for (let i = at + direction; i >= 0 && i < visits.length; i += direction) {
      const visit = visits[i]!;
      if (!same(here, visit) && !empty(visit) && exists(visit)) return i;
    }
    return -1;
  }

  return {
    /** A new move. What was forward of him is dropped. */
    visit(visit: Visit) {
      if (same(visits[at], visit)) return;
      visits = visits.slice(0, at + 1);
      if (empty(visits[at])) visits.pop();
      if (!same(visits.at(-1), visit)) visits.push(visit);
      at = visits.length - 1;
    },
    can: (direction: -1 | 1) => find(direction) >= 0,
    /** Moves there. `undo` takes the step back, for a place that could not be shown. */
    step(direction: -1 | 1) {
      let to = find(direction);
      if (to < 0) return null;
      if (empty(visits[at])) {
        visits.splice(at, 1);
        if (to > at) to -= 1;
      }
      const was = at;
      at = to;
      return {
        visit: visits[at]!,
        undo: () => {
          if (at === to) at = Math.min(was, visits.length - 1);
        },
      };
    },
    /** A draft that became a session is that session. */
    became(place: PlaceRef, conversationId: string) {
      const key = draftKey(place);
      visits = visits.map((v) => (id(v) === key ? { conversationId } : v));
    },
  };
}
