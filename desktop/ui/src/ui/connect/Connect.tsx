// The first run of the app: the gateway's address and session token, or the demo.
import { Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';

interface Props {
  initialAddress: string;
  keychain: boolean;
  /** Both reject with the message to show. */
  onConnect(address: string, token: string): Promise<void>;
  onDemo(): Promise<void>;
}

export function Connect({ initialAddress, keychain, onConnect, onDemo }: Props) {
  const [address, setAddress] = useState(initialAddress);
  const [token, setToken] = useState('');
  const [shown, setShown] = useState(false);
  const [busy, setBusy] = useState<'connect' | 'demo' | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function run(what: 'connect' | 'demo', action: () => Promise<void>) {
    if (busy) return;
    setBusy(what);
    setError(null);
    try {
      await action();
    } catch (failure) {
      setError(String(failure));
      setBusy(null);
    }
  }

  return (
    <main className="connect">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void run('connect', () => onConnect(address, token));
        }}
      >
        <h1>Ortzi</h1>
        <p className="connect-sub">Connect to your Hermes gateway.</p>
        <label htmlFor="connect-address">Gateway address</label>
        <input
          id="connect-address"
          autoFocus
          autoComplete="off"
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          placeholder="http://host:9119"
          readOnly={busy !== null}
          value={address}
          onChange={(e) => setAddress(e.target.value)}
        />
        <label htmlFor="connect-token">Session token</label>
        <span className="connect-token">
          <input
            id="connect-token"
            type={shown ? 'text' : 'password'}
            autoComplete="off"
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            placeholder="Paste session token"
            readOnly={busy !== null}
            value={token}
            onChange={(e) => setToken(e.target.value)}
          />
          <button
            type="button"
            className="ib"
            aria-label={shown ? 'Hide token' : 'Show token'}
            onClick={() => setShown(!shown)}
          >
            {shown ? <EyeOff size={16} /> : <Eye size={16} />}
          </button>
        </span>
        {!keychain && (
          <p className="connect-note">
            No system keychain here: the token is kept only until you quit.
          </p>
        )}
        {error && (
          <p className="coreerr" role="alert">
            {error}
          </p>
        )}
        <button type="submit" className="btn btn-p" disabled={busy !== null}>
          {busy === 'connect' ? (
            <>
              <span className="mk mk-work" aria-hidden="true" />
              Connecting…
            </>
          ) : (
            'Connect'
          )}
        </button>
        <button
          type="button"
          className="btn btn-q"
          disabled={busy !== null}
          onClick={() => void run('demo', onDemo)}
        >
          Try the demo
        </button>
      </form>
    </main>
  );
}
