// The cards that take a value of his. A password, a key or a code stays in its field: it is in no
// state and no draft, and it goes from the field to the core.
import { ArrowUp } from 'lucide-react';
import { useId, useRef, useState, type FormEvent, type RefObject } from 'react';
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

/**
 * The fields and actions of a tool server connection card. Secret values stay in the DOM inputs
 * only — never in React state, drafts or logs — and go straight from the inputs to the core.
 */
export function ConnectionFields({ conversationId, request }: Of<'connection'>) {
  const store = useCoreStore();
  const baseId = useId();
  const inputs = useRef(new Map<string, HTMLInputElement>());
  const requestId = request.id;
  const { fields, phase, action } = request;
  const allFilled = () =>
    fields.every((f) => {
      if (!f.required) return true;
      const el = inputs.current.get(f.name);
      const val = el ? el.value : f.secret ? '' : f.default;
      return val.trim().length > 0;
    });
  const [ready, setReady] = useState(() =>
    fields.every((f) => !f.required || (!f.secret && f.default.trim().length > 0)),
  );

  if (phase === 'connecting') {
    return (
      <div className="req-act">
        <Skip conversationId={conversationId} requestId={requestId} />
      </div>
    );
  }

  if (fields.length === 0) {
    return (
      <div className="req-act">
        <button
          type="button"
          className="btn btn-p"
          onClick={() =>
            void store.send({
              method: 'answerConnection',
              params: { conversationId, requestId, values: {} },
            })
          }
        >
          {action}
        </button>
        <Skip conversationId={conversationId} requestId={requestId} />
      </div>
    );
  }

  const oneSecret = fields.length === 1 && fields[0]!.secret;
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!allFilled()) return;
    const values: Record<string, string> = {};
    for (const f of fields) {
      const val = inputs.current.get(f.name)?.value ?? '';
      if (val.length > 0) values[f.name] = val;
    }
    void store.send({
      method: 'answerConnection',
      params: { conversationId, requestId, values },
    });
  };

  const bind = (name: string) => (el: HTMLInputElement | null) => {
    if (el) inputs.current.set(name, el);
    else inputs.current.delete(name);
  };

  return (
    <form onSubmit={submit} onKeyDown={holdComposing}>
      {oneSecret ? (
        <div className="req-f">
          <input
            ref={bind(fields[0]!.name)}
            type="password"
            data-value=""
            aria-label={fields[0]!.name}
            placeholder={fields[0]!.name}
            onInput={() => setReady(allFilled())}
            {...PRIVATE}
          />
          <button type="submit" className="send" aria-label="Send" title="Send (↵)" disabled={!ready}>
            <span className="send-c">
              <ArrowUp size={17} strokeWidth={2} />
            </span>
          </button>
        </div>
      ) : (
        fields.map((f, index) => {
          const inputId = `${baseId}-${index}`;
          return (
            <div className="req-grp" key={f.name}>
              <label className="req-lab" htmlFor={inputId}>
                {f.name}
              </label>
              <div className="req-f">
                <input
                  id={inputId}
                  ref={bind(f.name)}
                  type={f.secret ? 'password' : 'text'}
                  className={f.secret ? undefined : 'plain'}
                  data-value=""
                  placeholder={f.secret ? 'Value' : ''}
                  defaultValue={f.secret ? '' : f.default}
                  onInput={() => setReady(allFilled())}
                  {...PRIVATE}
                />
              </div>
            </div>
          );
        })
      )}
      <div className="req-act">
        {!oneSecret && (
          <button type="submit" className="btn btn-p" disabled={!ready}>
            {action}
          </button>
        )}
        <small>{KEY_NOTE}</small>
        <Skip conversationId={conversationId} requestId={requestId} />
      </div>
    </form>
  );
}
