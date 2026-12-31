// What waits for an answer: one button with the sign and the count, which opens a panel.
import { memo } from 'react';
import type { NeedsYouRow } from '../../core/types';
import { Avatar } from '../Avatar';
import { useCore, useCoreStore } from '../core';
import { since } from '../format';
import { Mark } from '../Mark';
import { useNow } from '../useNow';
import { RailPanel } from './RailPanel';

const NeedRow = memo(function NeedRow({ row, onOpen }: { row: NeedsYouRow; onOpen: () => void }) {
  const store = useCoreStore();
  const waiting = useNow((now) => since(row.sinceMs, now));
  return (
    <button
      type="button"
      className="navrow nrow"
      data-row=""
      onClick={() => {
        onOpen();
        store.open(row.conversationId);
      }}
    >
      <Avatar face={row.face} size={30} mark="needsYou" />
      <span className="nx">
        <span className="nt">{row.asked}</span>
        <span className="nm cut">
          {row.place} · {waiting}
        </span>
      </span>
    </button>
  );
});

export function NeedsYou({ rail }: { rail: boolean }) {
  const rows = useCore((s) => s.roster?.needsYou);
  if (!rows?.length) return null;
  const icon = (
    <>
      {!rail && <span className="grow">Needs you</span>}
      <Mark mark="needsYou" />
      <b>{rows.length}</b>
    </>
  );
  return (
    <RailPanel title="Needs you" label={`Needs you: ${rows.length}`} icon={icon}>
      {(close) => rows.map((row) => <NeedRow key={row.conversationId} row={row} onOpen={close} />)}
    </RailPanel>
  );
}
