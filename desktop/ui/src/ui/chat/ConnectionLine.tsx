// A thin quiet strip on the chat while the core is away from its gateway.
import { useCore, useCoreStore } from '../core';
import { dragStrip } from '../frame';

export function ConnectionLine() {
  const state = useCore((s) => s.roster?.connection?.state);
  const message = useCore((s) => s.roster?.connection?.message);
  const retry = useCore((s) => s.roster?.connection?.retry);
  const store = useCoreStore();
  // After a press the strip stays, and says so until the core says how it went.
  const trying = retry === 'trying';
  if (!state || state === 'online' || (state === 'returning' && !trying)) return null;
  return (
    <div className="connline" role="status" aria-label="Connection" {...dragStrip}>
      {trying && <i className="ring" aria-hidden />}
      <span className="cut">
        {trying || state === 'connecting' ? 'Connecting…' : 'Offline'}
        {!trying && message && ` · ${message}`}
      </span>
      {retry === 'offered' && (
        <button
          type="button"
          className="retry"
          onClick={() => void store.attempt({ method: 'retryConnection', params: {} })}
        >
          Retry
        </button>
      )}
    </div>
  );
}
