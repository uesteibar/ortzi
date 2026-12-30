// A thin quiet strip on the chat while the core is away from its gateway.
import { useCore } from '../core';
import { dragStrip } from '../frame';

export function ConnectionLine() {
  const state = useCore((s) => s.roster?.connection?.state);
  const message = useCore((s) => s.roster?.connection?.message);
  if (!state || state === 'online') return null;
  return (
    <div className="connline" role="status" aria-label="Connection" {...dragStrip}>
      <span className="cut">
        {state === 'connecting' ? 'Connecting…' : 'Offline'}
        {message && ` · ${message}`}
      </span>
    </div>
  );
}
