// The bar of ⌘F, over the top right of the chat. It moves nothing of it.
import { ChevronDown, ChevronUp, Search, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useCore, useCoreStore } from '../core';
import { composing } from '../keys';
import { useEscape } from '../useEscape';
import { arrived, canGoOlder, closeFind, type Find, find, lookFor, refresh, step } from './find';

const LABEL = 'Find in this chat';

function count({ text, known, hits, at, looking, ended }: Find, older: boolean) {
  if (looking) return 'Looking…';
  if (!text.trim() || !known) return '';
  if (hits.length) return `${hits.indexOf(at ?? '') + 1} of ${hits.length}`;
  return older && !ended ? '↵ looks further back' : 'No match';
}

export function FindBar() {
  const store = useCoreStore();
  const id = useCore((s) => s.conversation?.id);
  const now = find.use();
  if (!now || now.conversationId !== id) return null;
  return <Bar key={now.opening} now={now} store={store} />;
}

function Bar({ now, store }: { now: Find; store: ReturnType<typeof useCoreStore> }) {
  const items = useCore((s) => s.conversation!.items);
  const older = useCore((s) => s.conversation!.hasOlder);
  const field = useRef<HTMLInputElement>(null);
  const before = useRef<Element | null>(null);

  const close = () => {
    const back = before.current;
    // The keys go back to where they were, if they were here at the end.
    if (field.current!.closest('form')!.contains(document.activeElement) && back?.isConnected) {
      (back as HTMLElement).focus();
    }
    closeFind(store);
  };
  useEscape(true, close, true);

  useEffect(() => {
    before.current = document.activeElement;
    field.current!.focus();
    field.current!.select();
    arrived(store);
  }, [store]);
  useEffect(() => refresh(store), [store, items]);

  const at = now.hits.indexOf(now.at ?? '');
  return (
    <div className="findbar">
      <form
        className="findbar-in"
        data-find-bar=""
        role="search"
        aria-label={LABEL}
        onSubmit={(e) => e.preventDefault()}
      >
        <Search size={15} />
        <input
          ref={field}
          data-find=""
          aria-label={LABEL}
          placeholder={LABEL}
          autoComplete="off"
          spellCheck={false}
          value={now.text}
          onChange={(e) => lookFor(store, e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== 'Enter' || composing(e.nativeEvent)) return;
            e.preventDefault();
            void step(store, e.shiftKey ? -1 : 1);
          }}
        />
        <span className="findbar-n" role="status">
          {count(now, older)}
        </span>
        <button
          type="button"
          aria-label="Earlier match"
          disabled={!canGoOlder(now, older)}
          onClick={() => void step(store, 1)}
        >
          <ChevronUp size={16} />
        </button>
        <button
          type="button"
          aria-label="Later match"
          disabled={at <= 0}
          onClick={() => void step(store, -1)}
        >
          <ChevronDown size={16} />
        </button>
        <button type="button" aria-label="Close find" onClick={close}>
          <X size={16} />
        </button>
      </form>
    </div>
  );
}
