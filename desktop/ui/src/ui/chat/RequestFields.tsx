// The cards that take a value of his. A password, a key or a code stays in its field: it is in no
// state and no draft, and it goes from the field to the core.
import { ArrowUp } from 'lucide-react';
import { useRef, useState, type FormEvent, type RefObject } from 'react';
import type { Request, SecretKind } from '../../core/types';
import { useCoreStore } from '../core';
import { holdComposing } from '../keys';

type Of<T extends Request['type']> = { conversationId: string; request: Extract<Request, { type: T }> };

const FIELD: Record<SecretKind, string> = {
  key: 'Value',
  sudo: 'Password',
  unlock: 'Master password',
  code: 'Code',
};
const KEY_NOTE = 'Saved on the gateway. The bot does not see it.';

/** Nothing completes, corrects or remembers what he types here. */
const PRIVATE = {
  autoComplete: 'off',
  autoCorrect: 'off',
  autoCapitalize: 'off',
  spellCheck: false,
} as const;

function Masked(props: { label: string; field: RefObject<HTMLInputElement | null>; onHas(has: boolean): void }) {
  return (
    <input
      ref={props.field}
      type="password"
      data-value=""
      aria-label={props.label}
      placeholder={props.label}
      onInput={(event) => props.onHas(event.currentTarget.value.length > 0)}
      {...PRIVATE}
    />
  );
}

/** At the far end of the buttons. */
function Skip({ conversationId, requestId }: { conversationId: string; requestId: string }) {
  const store = useCoreStore();
  return (
    <button
      type="button"
      className="btn btn-q far"
      onClick={() => void store.send({ method: 'skipRequest', params: { conversationId, requestId } })}
    >
      Skip
    </button>
  );
}

export function SecretFields({ conversationId, request }: Of<'secret'>) {
  const store = useCoreStore();
  const field = useRef<HTMLInputElement>(null);
  const [has, setHas] = useState(false);
  const requestId = request.id;
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const { value } = field.current!;
    if (value) void store.send({ method: 'answerSecret', params: { conversationId, requestId, value } });
  };
  return (
    <form onSubmit={submit} onKeyDown={holdComposing}>
      <div className="req-f">
        <Masked label={FIELD[request.kind]} field={field} onHas={setHas} />
        <button type="submit" className="send" aria-label="Send" title="Send (↵)" disabled={!has}>
          <span className="send-c">
            <ArrowUp size={17} strokeWidth={2} />
          </span>
        </button>
      </div>
      <div className="req-act">
        {request.kind === 'key' && <small>{KEY_NOTE}</small>}
        <Skip conversationId={conversationId} requestId={requestId} />
      </div>
    </form>
  );
}

export function LoginFields({ conversationId, request }: Of<'login'>) {
  const store = useCoreStore();
  const [identifier, setIdentifier] = useState('');
  const password = useRef<HTMLInputElement>(null);
  const [has, setHas] = useState(false);
  const requestId = request.id;
  const ready = !!identifier.trim() && has;
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!ready) return;
    const params = { conversationId, requestId, identifier, password: password.current!.value };
    void store.send({ method: 'answerLogin', params });
  };
  return (
    <form onSubmit={submit} onKeyDown={holdComposing}>
      <div className="req-f">
        <input
          type="text"
          data-value=""
          aria-label="Email or user name"
          placeholder="Email or user name"
          value={identifier}
          onChange={(event) => setIdentifier(event.target.value)}
          {...PRIVATE}
        />
      </div>
      <div className="req-f">
        <Masked label="Password" field={password} onHas={setHas} />
      </div>
      <div className="req-act">
        <button type="submit" className="btn btn-p" disabled={!ready}>
          Save login
        </button>
        <Skip conversationId={conversationId} requestId={requestId} />
      </div>
    </form>
  );
}
