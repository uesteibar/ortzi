// The centred panel of ⌘K. In its second mode it shows only places: the place picker.
import { Plus, Search } from 'lucide-react';
import { Fragment, useEffect, useRef, useState, type ReactNode } from 'react';
import { draftKey, type CoreStore } from '../../core/store';
import type { FoundConversation, FoundMore, Place, Places, SearchResults } from '../../core/types';
import { drafts } from '../chat/drafts';
import { attached } from '../chat/attached';
import { voiceNotes } from '../chat/voice';
import { useCoreStore } from '../core';
import { Face } from '../Face';
import { when } from '../format';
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
        <Face face={row.face} size={20} />
        <span className="f-t cut">{row.title}</span>
        <span className="f-p cut">{row.path}</span>
        <span className="f-at">{when(row.timeMs, now)}</span>
      </>
    ),
    pick: () => openSession(store, row.conversationId),
  };
}

const noProject = (place: Place) => (place.projectId === null ? 'No project' : '');

function toPlace(store: CoreStore, { botId, projectId }: Place, opened: Opened) {
  const place = { botId, projectId };
  // A pick from the chip of a draft takes the typed text, the files and the voice note along.
  const from = opened.mode === 'places' && opened.textFrom ? draftKey(opened.textFrom) : null;
  const text = from && from !== draftKey(place) ? drafts.get(from) : undefined;
  if (from && text) {
    drafts.set(draftKey(place), text);
    drafts.delete(from);
  }
  if (from) {
    attached.move(from, draftKey(place));
    voiceNotes.move(from, draftKey(place));
  }
  void store.startDraft(place);
}

function searchGroups(store: CoreStore, results: SearchResults, opened: Opened, now: number): Group[] {
  return [
    { label: 'Bot chats', rows: results.botChats.map((row) => found(store, row, now)) },
    { label: 'Sessions', rows: results.sessions.map((row) => found(store, row, now)) },
    {
      label: 'New session',
      rows: results.newSession.map((place) => ({
        key: draftKey(place),
        content: (
          <>
            <span className="f-plus">
              <Plus size={13} />
            </span>
            <Face face={place.face} size={20} />
            <span className="f-t cut">New session in {place.label}</span>
            <span className="f-p cut">{noProject(place)}</span>
          </>
        ),
        pick: () => toPlace(store, place, opened),
      })),
    },
  ];
}

function placeGroups(store: CoreStore, { recent, all }: Places, query: string, opened: Opened): Group[] {
  const row = (group: string) => (place: Place): Choice => ({
    key: `${group}|${draftKey(place)}`,
    content: (
      <>
        <Face face={place.face} size={20} />
        <span className="f-t cut">{place.label}</span>
        <span className="f-p cut">{noProject(place)}</span>
      </>
    ),
    pick: () => toPlace(store, place, opened),
  });
  if (query) return [{ rows: all.map(row('match')) }];
  return [
    { label: 'Recent', rows: recent.map(row('recent')) },
    { label: 'All places', rows: all.map(row('all')) },
  ];
}

function More({ rows, now }: { rows: FoundMore[]; now: number }) {
  if (!rows.length) return null;
  return (
    <>
      <div className="f-h">More</div>
      {rows.map((row) => (
        <div
          className="f-row f-more"
          role="option"
          aria-selected={false}
          aria-disabled
          key={`${row.title}|${row.path}|${row.timeMs}`}
        >
          <Mark mark="none" />
          {row.face && <Face face={row.face} size={20} />}
          <span className="f-t cut">{row.title}</span>
          <span className="f-p cut">{row.path}</span>
          <span className="f-why">{row.reason}</span>
          <span className="f-at">{when(row.timeMs, now)}</span>
        </div>
      ))}
    </>
  );
}

function Panel({ opened }: { opened: Opened }) {
  const store = useCoreStore();
  const places = opened.mode === 'places';
  const [typed, setTyped] = useState('');
  const [selected, setSelected] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const before = useRef<Element | null>(null);
  const query = typed.trim();
  const answer = useAnswer<SearchResults | Places>(places ? 'places' : 'search', query);
  const [now] = useState(() => Date.now()); // as of when he opened it

  const close = () => finder.set(null);
  useEscape(true, () => {
    close();
    if (before.current instanceof HTMLElement) before.current.focus();
  });

  useEffect(() => {
    before.current = document.activeElement;
    input.current!.focus();
  }, []);

  const groupsOf = (result: SearchResults | Places | undefined, asked: string): Group[] => {
    if (!result) return [];
    return 'all' in result
      ? placeGroups(store, result, asked, opened)
      : searchGroups(store, result, opened, now);
  };
  const groups = groupsOf(answer.result, answer.query ?? '');
  const rows = groups.flatMap((group) => group.rows);
  const more = answer.result && 'more' in answer.result ? answer.result.more : [];
  const at = Math.min(selected, Math.max(0, rows.length - 1));

  useEffect(() => {
    list.current?.querySelector('.f-row.sel')?.scrollIntoView({ block: 'nearest' });
  }, [at, answer.result]);

  const pick = (row: Choice | undefined) => {
    if (!row) return;
    close();
    row.pick();
  };

  const onKeyDown = async (event: React.KeyboardEvent) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      setSelected(Math.max(0, Math.min(rows.length - 1, at + step)));
    } else if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
      event.preventDefault();
      pick(groupsOf(await answer.current(), query).flatMap((group) => group.rows)[at]);
    } else if (event.key === 'Tab') {
      event.preventDefault(); // nothing behind the panel takes the focus
    }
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
              setSelected(0);
            }}
            onKeyDown={(e) => void onKeyDown(e)}
          />
          <kbd>Esc</kbd>
        </div>
        <div className="f-list" id="flist" role="listbox" aria-label="Results" ref={list}>
          {groups.map((group) => (
            <Fragment key={group.label ?? ''}>
              {group.label && group.rows.length > 0 && <div className="f-h">{group.label}</div>}
              {group.rows.map((row) => {
                const mine = rows.indexOf(row);
                return (
                  <button
                    type="button"
                    tabIndex={-1}
                    className={`f-row${mine === at ? ' sel' : ''}`}
                    role="option"
                    aria-selected={mine === at}
                    data-mark={row.mark}
                    key={row.key}
                    onMouseDown={(e) => e.preventDefault()}
                    onMouseMove={() => setSelected(mine)}
                    onClick={() => pick(row)}
                  >
                    {row.content}
                  </button>
                );
              })}
            </Fragment>
          ))}
          <More rows={more} now={now} />
          {answer.result && !rows.length && !more.length && (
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
