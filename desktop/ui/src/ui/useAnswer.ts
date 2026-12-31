// What the core answers to a query. It is asked again when the query, the roster or what he keeps
// of his models changes.
import { useCallback, useEffect, useState } from 'react';
import { useCore, useCoreStore } from './core';

export function useAnswer<T>(
  method: 'search' | 'places' | 'models' | 'slash',
  /** `null`: nothing is asked. */
  query: string | null,
  /** What else the method takes. The same object for as long as it asks the same. */
  more?: object,
) {
  const store = useCoreStore();
  const revision = useCore((s) => s.roster?.revision);
  const modelPrefs = useCore((s) => s.modelPrefs);
  const [answer, setAnswer] = useState<{ query: string; all?: boolean; result: T } | null>(null);
  // The short list of models is not an answer for the whole one, nor the other way round.
  const all = (more as { all?: boolean } | undefined)?.all;
  const held = answer && answer.all === all ? answer : null;

  const ask = useCallback(
    (query: string) =>
      store.ask<T>(
        // The list of a "/" calls its query the text.
        method === 'slash'
          ? { method, params: { text: query, ...more } }
          : { method, params: { query, ...more } },
      ),
    [store, method, more],
  );

  useEffect(() => {
    if (query === null) return;
    let late = false;
    void ask(query).then((got) => {
      if (got && !late) setAnswer({ query, all, result: got.result });
    });
    return () => void (late = true);
  }, [ask, query, all, revision, modelPrefs]);

  return {
    /** The last answer. While he types it can be the one of the query before. */
    result: query === null ? undefined : held?.result,
    query: held?.query,
    /** The answer to what is in the field now. A key that picks must not use an older one. */
    current: async () => {
      if (query === null) return undefined;
      return held?.query === query ? held.result : (await ask(query))?.result;
    },
  };
}
