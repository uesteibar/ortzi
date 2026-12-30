// What the core answers to a query. It is asked again when the query, the roster or what he keeps
// of his models changes.
import { useEffect, useState } from 'react';
import { useCore, useCoreStore } from './core';

/** Whose models are asked for; with `all` also those that he does not keep. */
interface Scope {
  botId?: string;
  conversationId?: string;
  all?: boolean;
}

export function useAnswer<T>(
  method: 'search' | 'places' | 'models',
  query: string,
  { botId, conversationId, all }: Scope = {},
) {
  const store = useCoreStore();
  const revision = useCore((s) => s.roster?.revision);
  const modelPrefs = useCore((s) => s.modelPrefs);
  const [answer, setAnswer] = useState<{ query: string; all?: boolean; result: T } | null>(null);
  /** The short list is not an answer for the whole one, nor the other way round. */
  const held = answer && answer.all === all ? answer : null;

  useEffect(() => {
    let late = false;
    const params = { query, botId, conversationId, all };
    void store.ask<T>({ method, params }).then((got) => {
      if (got && !late) setAnswer({ query, all, result: got.result });
    });
    return () => void (late = true);
  }, [store, method, query, botId, conversationId, all, revision, modelPrefs]);

  return {
    /** The last answer. While he types it can be the one of the query before. */
    result: held?.result,
    query: held?.query,
    /** The answer to what is in the field now. A key that picks must not use an older one. */
    current: async () => {
      if (held?.query === query) return held.result;
      const params = { query, botId, conversationId, all };
      return (await store.ask<T>({ method, params }))?.result;
    },
  };
}
