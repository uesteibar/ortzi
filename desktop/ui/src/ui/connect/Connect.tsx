// The first run of the app: the gateway's address and a sign-in, or the demo.
import { Eye, EyeOff } from 'lucide-react';
import { useReducer, useState } from 'react';
import { TopStrip } from '../frame';
import { holdComposing } from '../keys';
import { initialState, reduce, type Field } from './state';

export type SignIn = { username: string; password: string } | { token: string };

interface Props {
  initialAddress: string;
  keychain: boolean;
  /** Both reject with the message to show. */
  onConnect(address: string, signIn: SignIn): Promise<void>;
  onDemo(): Promise<void>;
}

/** What every field of the form asks the system to leave alone. */
const PLAIN = {
  autoComplete: 'off',
  autoCapitalize: 'off',
  autoCorrect: 'off',
  spellCheck: false,
} as const;

export function Connect({ initialAddress, keychain, onConnect, onDemo }: Props) {
  const [state, dispatch] = useReducer(reduce, initialAddress, initialState);
  const [shown, setShown] = useState(false);
  const { method, address, username, password, token, busy, error } = state;
  const byPassword = method === 'password';
  const secretName = byPassword ? 'password' : 'token';

  async function run(what: 'connect' | 'demo', action: () => Promise<void>) {
    if (busy) return;
    dispatch({ type: 'start', what });
    try {
      await action();
    } catch (failure) {
      dispatch({ type: 'failed', message: String(failure) });
    }
  }

  const field = (name: Field) => ({
    ...PLAIN,
    id: `connect-${name}`,
    readOnly: busy !== null,
    value: state[name],
    onChange: (e: { target: { value: string } }) =>
      dispatch({ type: 'edit', field: name, value: e.target.value }),
  });

  return (
    <main className="connect">
      <TopStrip className="winstrip" />
      <form
        onKeyDown={holdComposing}
        onSubmit={(e) => {
          e.preventDefault();
          const signIn = byPassword ? { username, password } : { token };
          void run('connect', () => onConnect(address, signIn));
        }}
      >
        <h1>Ortzi</h1>
        <p className="connect-sub">Connect to your Hermes gateway.</p>
        <label htmlFor="connect-address">Gateway address</label>
        <input {...field('address')} autoFocus placeholder="http://host:9119" />
        {byPassword && (
          <>
            <label htmlFor="connect-username">Username</label>
            <input {...field('username')} />
          </>
        )}
        <label htmlFor={`connect-${secretName}`}>{byPassword ? 'Password' : 'Session token'}</label>
        <span className="connect-secret">
          <input
            key={secretName}
            {...field(secretName)}
            type={shown ? 'text' : 'password'}
            placeholder={byPassword ? undefined : 'Paste session token'}
          />
          <button
            type="button"
            className="ib"
            aria-label={`${shown ? 'Hide' : 'Show'} ${secretName}`}
            onClick={() => setShown(!shown)}
          >
            {shown ? <EyeOff size={16} /> : <Eye size={16} />}
          </button>
        </span>
        {!keychain && (
          <p className="connect-note">
            No system keychain here: the {secretName} is kept only until you quit.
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
              <span className="loading" aria-hidden="true" />
              Connecting…
            </>
          ) : (
            'Connect'
          )}
        </button>
        <button
          type="button"
          className="connect-swap"
          disabled={busy !== null}
          onClick={() => {
            setShown(false);
            dispatch({ type: 'swap' });
          }}
        >
          {byPassword ? 'Use a session token instead' : 'Use a password instead'}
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
