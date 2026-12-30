// The pinned sessions of all bots, over the bots in list mode. Without a pin there is no section.
import { SessionEntry } from '../column/Rows';
import { useCore } from '../core';

export function Pinned() {
  const rows = useCore((s) => s.roster?.pinned);
  if (!rows?.length) return null;
  return (
    <section className="sec" aria-label="Pinned">
      <h2 className="sec-h">Pinned</h2>
      {rows.map((row) => (
        <SessionEntry key={row.session.conversationId} row={row.session} face={row.face} />
      ))}
    </section>
  );
}
