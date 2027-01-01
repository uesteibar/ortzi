// "/" at the start of the composer: the skills that the core lists, in a list box that belongs to
// the field. The keys stay in the field.
import {
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { createPortal } from 'react-dom';
import type { SlashList, SlashRow } from '../../core/types';
import { composing } from '../keys';
import { DROPS, useLeave } from '../motion';
import { useAnswer } from '../useAnswer';
import { placeTimes } from './timePlace';

const SLASH = '/';
/** From the composer to the list, in px. */
const GAP = 8;

interface Props {
  /** Of the text in the field, and of no other. */
  textKey: string;
  /** `null` while there is to be no list: he edits a queued message. */
  text: string | null;
  conversationId: string | null;
  /** The bot of a draft. */
  botId: string | undefined;
  /** The list hangs over this. */
  over: RefObject<HTMLElement | null>;
  /** The field takes this text and keeps the focus. */
  onComplete(text: string): void;
  /** What Enter does where the list has nothing to complete. */
  onSend(): void;
}

export function useSlash(props: Props) {
  const { textKey, text, conversationId, botId, over, onComplete, onSend } = props;
  const id = useId();
  const asked = text?.trimStart().startsWith(SLASH) ? text : null;
  const target = useMemo(
    () => (conversationId ? { conversationId } : { botId }),
    [conversationId, botId],
  );
  const answer = useAnswer<SlashList>('slash', asked, target);
  /** The chosen row, for the text that it was chosen in. */
  const [pick, setPick] = useState({ text: '', at: 0 });
  /** Esc closed the list of this field. It stays closed until he starts a new "/". */
  const [closed, setClosed] = useState<string | null>(null);
  if (text !== null && !asked && closed === textKey) setClosed(null);
  const [focused, setFocused] = useState(false);
  const rows = asked && focused && closed !== textKey ? (answer.result?.rows ?? []) : [];
  const open = rows.length > 0;
  const at = pick.text === asked ? Math.min(pick.at, rows.length - 1) : 0;
  const optionId = (i: number) => `${id}-${i}`;

  const complete = (row: SlashRow) => onComplete(`${SLASH}${row.name} `);

  /** The rows on screen can be those of the letter before: a key that picks waits for its own. */
  const take = async (enter: boolean) => {
    const own = (await answer.current())?.rows ?? [];
    const row = own[at] ?? own[0];
    // A name that is typed whole needs no completing.
    if (enter && (!row || `${SLASH}${row.name}` === asked)) onSend();
    else if (row) complete(row);
  };

  /** `true` when the key was the list's. */
  const onKeyDown = (e: KeyboardEvent) => {
    if (!open) return false;
    // The keys of an input method are its own.
    if (composing(e.nativeEvent)) {
      // Its Esc does not leave the field.
      if (e.key === 'Escape') e.stopPropagation();
      return false;
    }
    const control = e.ctrlKey && !e.metaKey && !e.altKey;
    const bare = !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey;
    let step = 0;
    if ((bare && e.key === 'ArrowDown') || (control && e.key === 'n')) step = 1;
    if ((bare && e.key === 'ArrowUp') || (control && e.key === 'p')) step = -1;
    if (step) setPick({ text: asked!, at: Math.max(0, Math.min(rows.length - 1, at + step)) });
    else if (bare && e.key === 'Escape') setClosed(textKey);
    else if (bare && (e.key === 'Enter' || e.key === 'Tab')) void take(e.key === 'Enter');
    else return false;
    // Esc must not leave the field or stop the turn, and ⌃N is not a new session here.
    e.preventDefault();
    e.stopPropagation();
    return true;
  };

  return {
    /** Sent during a turn, the text waits in the queue. */
    waits: !!asked && !!answer.result?.waits,
    onKeyDown,
    onFocus: () => setFocused(true),
    onBlur: () => setFocused(false),
    /** What the field says of its list. */
    field: {
      'aria-haspopup': 'listbox',
      'aria-autocomplete': 'list',
      'aria-controls': open ? id : undefined,
      'aria-activedescendant': open ? optionId(at) : undefined,
    } as const,
    list: open ? (
      <List
        id={id}
        rows={rows}
        at={at}
        over={over}
        optionId={optionId}
        onAt={(i) => setPick({ text: asked!, at: i })}
        onTake={complete}
      />
    ) : null,
  };
}

/** The name, with the part that matched in bold. */
function name({ name, from, to }: SlashRow): ReactNode {
  return (
    <b>
      {SLASH}
      {name.slice(0, from)}
      {to > from && <mark>{name.slice(from, to)}</mark>}
      {name.slice(to)}
    </b>
  );
}

interface ListProps {
  id: string;
  rows: SlashRow[];
  at: number;
  over: RefObject<HTMLElement | null>;
  optionId(at: number): string;
  onAt(at: number): void;
  onTake(row: SlashRow): void;
}

function List({ id, rows, at, over, optionId, onAt, onTake }: ListProps) {
  const pop = useRef<HTMLDivElement>(null);
  const leaves = useLeave(DROPS, () => true, pop);
  const list = useRef<HTMLDivElement>(null);

  // The foot of the chat clips what is over it: the list hangs on the page, in line with the
  // composer.
  useLayoutEffect(() => {
    const anchor = over.current!;
    const put = () => {
      const box = anchor.getBoundingClientRect();
      Object.assign(pop.current!.style, {
        left: `${box.left}px`,
        bottom: `${innerHeight - box.top + GAP}px`,
        width: `${box.width}px`,
      });
    };
    put();
    const sizes = new ResizeObserver(put);
    sizes.observe(anchor);
    addEventListener('resize', put);
    return () => {
      sizes.disconnect();
      removeEventListener('resize', put);
    };
  }, [over]);

  useEffect(() => {
    list.current!.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
  }, [at, rows]);

  // It floats over the chat: a time under it moves, and moves back when it goes.
  useLayoutEffect(() => {
    placeTimes();
    return () => void requestAnimationFrame(placeTimes);
  });

  return createPortal(
    // A press keeps the focus in the field.
    <div
      className="slash"
      ref={leaves}
      onMouseDown={(e) => e.preventDefault()}
      // It grows into place: its upper edge is where it stays only now.
      onAnimationEnd={placeTimes}
    >
      <div className="slash-l" role="listbox" id={id} aria-label="Skills" ref={list}>
        {rows.map((row, i) => (
          <button
            key={row.name}
            id={optionId(i)}
            type="button"
            role="option"
            tabIndex={-1}
            aria-selected={i === at}
            onMouseMove={() => i !== at && onAt(i)}
            onClick={() => onTake(row)}
          >
            {name(row)} <span className="cut">{row.about}</span>
          </button>
        ))}
      </div>
    </div>,
    document.body,
  );
}
