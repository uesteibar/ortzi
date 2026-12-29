// What the core answers to a query. It is asked again when the query or the roster changes.
import { useEffect, useState } from 'react';
import { useCore, useCoreStore } from './core';

export function useAnswer<T>(method: 'search' | 'places' | 'models', query: string) {
  const store = useCoreStore();
  const revision = useCore((s) => s.roster?.revision);
  const [answer, setAnswer] = useState<{ query: string; result: T } | null>(null);

  useEffect(() => {
    let late = false;
    void store.ask<T>({ method, params: { query } }).then((got) => {
      if (got && !late) setAnswer({ query, result: got.result });
    });
    return () => void (late = true);
  }, [store, method, query, revision]);

  return {
    /** The last answer. While he types it can be the one of the query before. */
    result: answer?.result,
    query: answer?.query,
    /** The answer to what is in the field now. A key that picks must not use an older one. */
    current: async () =>
      answer?.query === query
        ? answer.result
        : (await store.ask<T>({ method, params: { query } }))?.result,
  };
}
