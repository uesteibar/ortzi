// A title as a text field, in its place. Enter saves, Esc cancels, and leaving it saves.
import { useLayoutEffect, useRef, useState } from 'react';
import { useCoreStore } from './core';
import { composing } from './keys';
import { useEscape } from './useEscape';

interface Props {
  conversationId: string;
  title: string;
  /** `focused`: the field still had the focus, so it can go back where it came from. */
  onDone(focused: boolean): void;
}

export function RenameField({ conversationId, title, onDone }: Props) {
  const store = useCoreStore();
  const input = useRef<HTMLInputElement>(null);
  /** The title as it was when he started: only what he changed is sent. */
  const [was] = useState(title);
  const done = useRef(false);

  /** `typed` is null when he cancels. A refused title is announced, and the old one stays. */
  const finish = async (typed: string | null) => {
    if (done.current) return;
    done.current = true;
    const next = typed?.trim();
    if (next !== undefined && next !== was) {
      // The field stays until the answer, so that the old title does not show in between.
      if (input.current) input.current.readOnly = true;
      await store.send({ method: 'renameSession', params: { conversationId, title: next } });
    }
    onDone(input.current !== null && document.activeElement === input.current);
  };
  useEscape(true, () => void finish(null));

  useLayoutEffect(() => {
    const node = input.current!;
    node.focus();
    node.select();
    // Taken off the screen with something typed: he went elsewhere without leaving the field.
    return () => {
      if (node.value !== was) void finish(node.value);
    };
    // Once: `finish` keeps to what the first render had.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <input
      ref={input}
      className="rename"
      type="text"
      aria-label="Session title"
      autoComplete="off"
      spellCheck={false}
      defaultValue={was}
      onBlur={(e) => void finish(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && !composing(e.nativeEvent)) void finish(e.currentTarget.value);
      }}
    />
  );
}
