// What waits for an answer. A count on the rail that opens a panel; rows in list mode.
import { memo } from 'react';
import type { NeedsYouRow } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { Avatar } from '../Avatar';
import { since } from '../format';
import { Mark } from '../Mark';
import { useNow } from '../useNow';
import { RailPanel } from './RailPanel';

const NeedRow = memo(function NeedRow({ row, onOpen }: { row: NeedsYouRow; onOpen?: () => void }) {
  const store = useCoreStore();
  const waiting = useNow((now) => since(row.sinceMs, now));
  return (
    <button
      type="button"
      className="navrow nrow"
      data-row=""
      onClick={() => {
        onOpen?.();
        store.open(row.conversationId);
      }}
    >
      <Avatar face={row.face} size={22} />
      <span className="nx">
        <span className="nt">{row.asked}</span>
        <span className="nm cut">
          {row.place} · {waiting}
        </span>
      </span>
      <Mark mark="needsYou" />
    </button>
  );
});

export function NeedsYou({ rail }: { rail: boolean }) {
  const rows = useCore((s) => s.roster?.needsYou);
  if (!rows?.length) return null;
  if (rail) {
    return (
      <RailPanel title="Needs you" label={`Needs you: ${rows.length}`} icon={<span>{rows.length}</span>}>
        {(close) =>
          rows.map((row) => <NeedRow key={row.conversationId} row={row} onOpen={close} />)
        }
      </RailPanel>
    );
  }
  return (
    <section className="sec" aria-label="Needs you">
      <h2 className="sec-h">Needs you</h2>
      {rows.map((row) => (
        <NeedRow key={row.conversationId} row={row} />
      ))}
    </section>
  );
}
