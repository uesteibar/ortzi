// The small sign of a connection that was lost moments ago. It must not read as a bot at work: it
// stands beside the app's own name, and says its word where that name is out of sight.
import { useCore } from './core';
import { value } from './screen';

/** Whether the Ortzi mark at the foot of the column of bots is in sight. */
export const markInSight = value(false);

export function ReturnSign({ word = false }: { word?: boolean }) {
  const on = useCore((s) => s.roster?.connection?.state === 'returning');
  return (
    <span className={`retsign${on ? ' on' : ''}`} role="status" aria-label="Connecting">
      <i className="ring" />
      {word && 'Connecting…'}
    </span>
  );
}

/** In the header of a chat, over the end of the title, so that nothing there moves. */
export function HeadSign() {
  return markInSight.useIs(true) ? null : <ReturnSign word />;
}
