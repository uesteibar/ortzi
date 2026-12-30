// The pinned sessions of all bots. A button on the rail that opens a panel; in list mode, a
// section over the bots. Without a pin there is neither.
import { Pin } from 'lucide-react';
import { SessionEntry } from '../column/Rows';
import { useCore } from '../core';
import { RailPanel } from './RailPanel';

export function Pinned({ rail }: { rail: boolean }) {
  const rows = useCore((s) => s.roster?.pinned);
  if (!rows?.length) return null;
  const entries = (close?: () => void) =>
    rows.map((row) => (
      <SessionEntry
        key={row.session.conversationId}
        row={row.session}
        face={row.face}
        onOpen={close}
      />
    ));
  if (rail) {
    return (
      <RailPanel title="Pinned" label="Pinned" icon={<Pin size={18} />}>
        {entries}
      </RailPanel>
    );
  }
  return (
    <section className="sec" aria-label="Pinned">
      <h2 className="sec-h">Pinned</h2>
      {entries()}
    </section>
  );
}
