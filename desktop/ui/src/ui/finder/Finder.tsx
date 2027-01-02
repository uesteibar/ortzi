// The centred panel of ⌘K. In its second mode it shows only places: the place picker.
import { Plus, Search } from 'lucide-react';
import { Fragment, useEffect, useRef, useState, type ReactNode } from 'react';
import { draftKey, type CoreStore } from '../../core/store';
import type {
  FoundConversation,
  FoundMessage,
  FoundMore,
  Place,
  Places,
  SearchCommand,
  SearchResults,
} from '../../core/types';
import { Avatar } from '../Avatar';
import { openFind } from '../chat/find';
import { useCore, useCoreStore } from '../core';
import { when } from '../format';
import { Caps } from '../HelpSheet';
import { type Command, COMMANDS } from '../keymap';
import { composing } from '../keys';
import { Mark, MARK_CLASS } from '../Mark';
import { unfold } from '../prefs';
import { placeOf } from '../roster';
import { finder, type Finder as Opened } from '../screen';
import { useAnswer } from '../useAnswer';
import { useEscape } from '../useEscape';

/** A row that ↑ ↓ can reach. */
interface Choice {
  key: string;
  mark?: string;
  /** The classes of a row that looks different. */
  look?: string;
  content: ReactNode;
  pick(): void;
}

interface Group {
  label?: string;
  rows: Choice[];
}

function openSession(store: CoreStore, conversationId: string) {
  const place = placeOf(store.getState().roster, conversationId);
  if (place) unfold(place.botId, place.projectId);
  store.open(conversationId);
}

function found(store: CoreStore, row: FoundConversation, now: number): Choice {
  return {
    key: row.conversationId,
    mark: MARK_CLASS[row.mark],
    content: (
      <>
        <Mark mark={row.mark} />
        <Avatar face={row.face} size={20} />
        <span className="f-t cut">{row.title}</span>
        <span className="f-p cut">{row.path}</span>
        <span className="f-at">{when(row.timeMs, now)}</span>
      </>
    ),
    pick: () => openSession(store, row.conversationId),
  };
}

/** A chat in which the words were said. It opens at the message. */
function said(store: CoreStore, row: FoundMessage, now: number): Choice {
  return {
    key: `said|${row.conversationId}`,
    look: row.reason === null ? ' f-lines' : ' f-lines f-more f-open',
    content: (
      <>
        <Mark mark="none" />
        <Avatar face={row.face} size={20} />
        <span className="f-two">
          <span className="f-top">
            <span className="f-t cut">{row.title}</span>
            <span className="f-p cut">{row.path}</span>
          </span>
          <span className="f-said cut">
            {row.his && <span className="f-who">You: </span>}
            {row.before}
            <b>{row.hit}</b>
            {row.after}
          </span>
        </span>
        {row.reason !== null && <span className="f-why">{row.reason}</span>}
        <span className="f-at">{when(row.timeMs, now)}</span>
      </>
    ),
    pick: () => {
      openSession(store, row.conversationId);
      openFind(row.conversationId, row.words);
    },
  };
}

const noProject = (place: Place) => (place.projectId === null ? 'No project' : '');

const toPlace = (store: CoreStore, { botId, projectId }: Place) =>
  void store.startDraft({ botId, projectId });

function searchGroups(
  store: CoreStore,
  results: SearchResults,
  messages: FoundMessage[],
  now: number,
): Group[] {
  return [
    { label: 'Waiting for you', rows: results.waiting.map((row) => found(store, row, now)) },
    { label: 'Recent', rows: results.recent.map((row) => found(store, row, now)) },
    { label: 'Bot chats', rows: results.botChats.map((row) => found(store, row, now)) },
    { label: 'Sessions', rows: results.sessions.map((row) => found(store, row, now)) },
    { label: 'In messages', rows: messages.map((row) => said(store, row, now)) },
    {
      label: 'New session',
      rows: results.newSession.map((place) => ({
        key: draftKey(place),
        content: (
          <>
            <span className="f-plus">
              <Plus size={13} />
            </span>
            <Avatar face={place.face} size={20} />
            <span className="f-t cut">New session in {place.label}</span>
            <span className="f-p cut">{noProject(place)}</span>
          </>
        ),
        pick: () => toPlace(store, place),
      })),
    },
  ];
}

function placeGroups(store: CoreStore, { recent, all }: Places, query: string): Group[] {
  const row = (group: string) => (place: Place): Choice => ({
    key: `${group}|${draftKey(place)}`,
    content: (
      <>
        <Avatar face={place.face} size={20} />
        <span className="f-t cut">{place.label}</span>
        <span className="f-p cut">{noProject(place)}</span>
      </>
    ),
    pick: () => toPlace(store, place),
  });
  if (query) return [{ rows: all.map(row('match')) }];
  return [
    { label: 'Recent', rows: recent.map(row('recent')) },
    { label: 'All places', rows: all.map(row('all')) },
  ];
}

/** With nothing typed, these are offered, at the end. */
const AT_REST = ['help', 'news'];

/** A command of the keymap, as `search` takes it. */
const asked = ({ id, name, label, words }: Command): SearchCommand => ({
  id,
  label: name ?? label,
  words: words ?? null,
});

const moreKey = (row: FoundMore) => `more|${row.title}|${row.path}|${row.timeMs}`;

function moreContent(row: FoundMore, now: number) {
  return (
    <>
      <Mark mark="none" />
      {row.face && <Avatar face={row.face} size={20} />}
      <span className="f-t cut">{row.title}</span>
      <span className="f-p cut">{row.path}</span>
      <span className="f-why">{row.reason}</span>
      <span className="f-at">{when(row.timeMs, now)}</span>
    </>
  );
}

/** What he can open of "More": an archived session. */
const moreChoices = (store: CoreStore, rows: FoundMore[], now: number): Choice[] =>
  rows.flatMap((row) => {
    const id = row.conversationId;
    if (id === null) return [];
    return {
      key: moreKey(row),
      look: ' f-more f-open',
      content: moreContent(row, now),
      pick: () => openSession(store, id),
    };
  });

const moreOf = (result: SearchResults | Places | undefined) =>
  result && 'more' in result ? result.more : [];

function Panel({ opened }: { opened: Opened }) {
  const store = useCoreStore();
  const places = opened.mode === 'places';
  const [typed, setTyped] = useState('');
  /** The row that he went to, by its key. None: the first one. */
  const [chosen, setChosen] = useState<string | null>(null);
  /** The first row of an answer, once he has seen it: what comes later goes around it. */
  const [lit, setLit] = useState<{ query?: string; key?: string }>({});
  const list = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const before = useRef<Element | null>(null);
  const query = typed.trim();
  // What he can do now, as it was when he opened this: the field takes the focus after.
  const [offered] = useState(() => COMMANDS.filter((c) => !places && c.offered?.(store)));
  const [search] = useState(() => (places ? undefined : { commands: offered.map(asked) }));
  const answer = useAnswer<SearchResults | Places>(places ? 'places' : 'search', query, search);
  const [now] = useState(() => Date.now()); // as of when he opened it
  // The chats in which it was said come later, by a push that names its query.
  const told = useCore((s) => s.said);
  const messages = told?.query === answer.query ? told : null;
  /** Nothing more comes for the rows on screen. */
  const whole = places || !answer.query || !!messages?.done;
  useEffect(() => {
    if (!places) void store.attempt({ method: 'searchMessages', params: { query } });
  }, [store, places, query]);
  useEffect(
    () => () => void store.attempt({ method: 'searchMessages', params: { query: '' } }),
    [store],
  );

  const close = () => finder.set(null);
  const giveBack = () => {
    if (before.current instanceof HTMLElement) before.current.focus();
  };
  useEscape(true, () => {
    close();
    giveBack();
  });

  useEffect(() => {
    before.current = document.activeElement;
    input.current!.focus();
  }, []);

  /** A command acts where he was: the focus goes back there first. */
  const commandGroup = (ids: readonly string[]): Group => ({
    label: 'Commands',
    rows: ids.flatMap((id) => {
      const command = offered.find((c) => c.id === id);
      if (!command) return [];
      return {
        key: `command|${id}`,
        content: (
          <>
            <span className="f-t cut">{command.name ?? command.label}</span>
            <Caps command={command} />
          </>
        ),
        pick: () => {
          giveBack();
          command.run!(store);
        },
      };
    }),
  });

  const groupsOf = (result: SearchResults | Places | undefined, asked: string): Group[] => {
    if (!result) return [];
    if ('all' in result) return placeGroups(store, result, asked);
    const rows = asked && told?.query === asked ? told.rows : [];
    const found = searchGroups(store, result, rows, now);
    return asked
      ? [commandGroup(result.commands), ...found]
      : [...found, commandGroup(AT_REST)];
  };
  const groups = groupsOf(answer.result, answer.query ?? '');
  const more = moreOf(answer.result);
  const openable = moreChoices(store, more, now);
  const rows = [...groups.flatMap((group) => group.rows), ...openable];
  const first = lit.query === answer.query ? lit.key : undefined;
  const at = Math.max(0, rows.findIndex((row) => row.key === (chosen ?? first)));
  const selected = rows[at]?.key;
  if (lit.query !== answer.query || lit.key !== selected) {
    setLit({ query: answer.query, key: selected });
  }

  useEffect(() => {
    list.current?.querySelector('.f-row.sel')?.scrollIntoView({ block: 'nearest' });
  }, [selected, answer.query, answer.result]);

  const pick = (row: Choice | undefined) => {
    if (!row) return;
    close();
    row.pick();
  };

  const onKeyDown = async (event: React.KeyboardEvent) => {
    // ⌃N and ⌃P move as ↓ and ↑ do, and so do Tab and ⇧Tab: the focus stays where it is.
    const ctrl = event.ctrlKey && !event.metaKey && !event.altKey;
    const tab = event.key === 'Tab';
    const down =
      event.key === 'ArrowDown' || (ctrl && event.key === 'n') || (tab && !event.shiftKey);
    if (down || tab || event.key === 'ArrowUp' || (ctrl && event.key === 'p')) {
      event.preventDefault();
      const step = down ? 1 : -1;
      setChosen(rows[Math.max(0, Math.min(rows.length - 1, at + step))]?.key ?? null);
    } else if (event.key === 'Enter' && !composing(event.nativeEvent)) {
      event.preventDefault();
      // What he sees, or of an answer that is still on its way the row that he will see.
      if (answer.query === query) return pick(rows[at]);
      const result = await answer.current();
      const next = [
        ...groupsOf(result, query).flatMap((group) => group.rows),
        ...moreChoices(store, moreOf(result), now),
      ];
      pick(next.find((row) => row.key === chosen) ?? next[0]);
    }
  };

  const option = (row: Choice) => {
    const mine = rows.findIndex((other) => other.key === row.key);
    return (
      <button
        type="button"
        tabIndex={-1}
        className={`f-row${row.look ?? ''}${mine === at ? ' sel' : ''}`}
        role="option"
        aria-selected={mine === at}
        data-mark={row.mark}
        key={row.key}
        onMouseDown={(e) => e.preventDefault()}
        onMouseMove={() => setChosen(row.key)}
        onClick={() => pick(row)}
      >
        {row.content}
      </button>
    );
  };

  const Icon = places ? Plus : Search;
  const label = places ? 'New session in…' : 'Search bot chats and sessions';
  return (
    <div className="finder">
      <div className="finder-bg" onClick={close} />
      <div
        className="finder-p"
        role="dialog"
        aria-modal="true"
        aria-label={places ? 'New session: pick a place' : 'Search'}
        // A click beside the rows leaves the focus on the panel, so its keys are heard here.
        tabIndex={-1}
        onKeyDown={(e) => void onKeyDown(e)}
      >
        <div className="f-in">
          <Icon size={17} />
          <input
            ref={input}
            role="combobox"
            aria-expanded="true"
            aria-controls="flist"
            placeholder={label}
            aria-label={label}
            autoComplete="off"
            spellCheck={false}
            value={typed}
            onChange={(e) => {
              setTyped(e.target.value);
              setChosen(null);
              setLit({});
            }}
          />
          <kbd>Esc</kbd>
        </div>
        <div className="f-list" id="flist" role="listbox" aria-label="Results" ref={list}>
          {groups.map((group) => (
            <Fragment key={group.label ?? ''}>
              {group.label && group.rows.length > 0 && <div className="f-h">{group.label}</div>}
              {group.rows.map((row) => option(row))}
            </Fragment>
          ))}
          {more.length > 0 && <div className="f-h">More</div>}
          {more.map((row) => {
            const choice = openable.find((other) => other.key === moreKey(row));
            if (choice) return option(choice);
            return (
              <div
                className="f-row f-more"
                role="option"
                aria-selected={false}
                aria-disabled
                key={moreKey(row)}
              >
                {moreContent(row, now)}
              </div>
            );
          })}
          {answer.result && whole && !rows.length && !more.length && (
            <p className="empty">
              {places ? 'No place matches' : 'Nothing matches'} “{answer.query}”.
            </p>
          )}
        </div>
        <div className="f-foot">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd>move
          </span>
          <span>
            <kbd>↵</kbd>
            {places ? 'start here' : 'open'}
          </span>
          <span>
            <kbd>Esc</kbd>close
          </span>
        </div>
      </div>
    </div>
  );
}

export function Finder() {
  const opened = finder.use();
  return opened && <Panel key={opened.mode} opened={opened} />;
}
