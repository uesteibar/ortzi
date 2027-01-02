// Copy of a whole message: the button beside its time, and what ⇧⌘C takes.
import { Check, Copy } from 'lucide-react';
import type { CoreStore } from '../../core/store';
import type { Item } from '../../core/types';
import { value } from '../screen';

/** How long the check of a copy stands. */
export const COPIED_MS = 1500;

/** All that a message says, as the core holds it: a reply's Markdown as the bot wrote it, his
 *  words, a voice note's transcript. Empty: there is nothing to copy. */
export const wordsOf = ({ body }: Item) =>
  body.type === 'reply' ? body.markdown : body.type === 'user' ? body.text : '';

/** The message whose words the clipboard just took. */
const copied = value<string | null>(null);
let timer: ReturnType<typeof setTimeout>;

export function copyMessage(item: Item) {
  // A copy that is refused says nothing, and shows no check.
  void navigator.clipboard?.writeText(wordsOf(item)).then(
    () => {
      clearTimeout(timer);
      copied.set(item.id);
      timer = setTimeout(() => copied.set(null), COPIED_MS);
    },
    () => {},
  );
}

/** The last reply of the open chat that says something. */
export function lastReply(store: CoreStore) {
  const { conversation, draft } = store.getState();
  // A new session is no chat yet.
  if (draft) return;
  return conversation?.items.findLast((i) => i.body.type === 'reply' && wordsOf(i));
}

/** `false`: there is none, and the key does what it would do without this. */
export function copyLastReply(store: CoreStore) {
  const reply = lastReply(store);
  if (!reply) return false;
  copyMessage(reply);
}

export function CopyMessage({ item }: { item: Item }) {
  const done = copied.useIs(item.id);
  return (
    <button
      type="button"
      className={done ? 'msgcopy done' : 'msgcopy'}
      aria-label={done ? 'Copied' : 'Copy message'}
      title="Copy message"
      onClick={() => copyMessage(item)}
    >
      <Copy className="copy-icon" size={15} />
      <Check className="done-icon" size={15} />
    </button>
  );
}
