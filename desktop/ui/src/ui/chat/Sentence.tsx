// The draft of a new session as one sentence. Its two dark words choose the place: the bot, then
// one of the bot's projects.
import { useCallback, useState, type MouseEvent } from 'react';
import type { Place, PlaceRef } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { Avatar } from '../Avatar';
import { type At, Menu, type MenuItem } from '../Menu';
import { changePlace } from '../newSession';
import { placeWithBot } from '../place';

const GAP_PX = 6;

interface Open {
  word: 'bot' | 'project';
  anchor: HTMLElement;
  at: At;
}

export function Sentence({ place }: { place: Place }) {
  const store = useCoreStore();
  const bots = useCore((s) => s.roster?.bots ?? []);
  const [open, setOpen] = useState<Open | null>(null);
  const close = useCallback(() => setOpen(null), []);
  const bot = bots.find((b) => b.id === place.botId);
  const projects = bot?.projects.filter((p) => p.id !== null) ?? [];
  const go = (to: PlaceRef) => changePlace(store, place, to);

  const botRows: MenuItem[] = bots.map((b) => {
    const checked = b.id === place.botId;
    const count = b.projects.filter((p) => p.id !== null).length;
    return {
      id: b.id,
      label: b.name,
      lead: <Avatar face={b.face} size={20} />,
      note: checked ? undefined : count ? `${count} project${count > 1 ? 's' : ''}` : 'no projects',
      checked,
      run: () => {
        if (!checked) go(placeWithBot(b, place.projectName));
      },
    };
  });
  const projectRows: MenuItem[] = [...projects, { id: null, name: 'No project' }].map((p) => ({
    id: p.id ?? '',
    label: p.name,
    checked: p.id === place.projectId,
    run: () => go({ botId: place.botId, projectId: p.id }),
  }));

  const word = (name: Open['word']) => ({
    type: 'button' as const,
    className: 'w',
    'aria-haspopup': 'menu' as const,
    'aria-expanded': open?.word === name,
    // The focus stays in an open menu, so that this press can close it.
    onMouseDown: (e: MouseEvent) => {
      if (open?.word === name) e.preventDefault();
    },
    onClick: (e: MouseEvent<HTMLElement>) => {
      const anchor = e.currentTarget;
      const box = anchor.getBoundingClientRect();
      setOpen(
        open?.word === name
          ? null
          : { word: name, anchor, at: { x: box.left, y: box.bottom + GAP_PX } },
      );
    },
  });

  return (
    <>
      <p className="say">
        Start a session with{' '}
        <button {...word('bot')}>
          <Avatar face={place.face} size={24} />
          <span className="cut">{place.botName}</span>
          <span className="chev" />
        </button>{' '}
        in{' '}
        <button {...word('project')}>
          <span className="cut">{place.projectName ?? 'no project'}</span>
          <span className="chev" />
        </button>
        .
      </p>
      {open && (
        <Menu
          key={open.word}
          at={open.at}
          anchor={open.anchor}
          heading={open.word === 'bot' ? 'Bots' : `Projects of ${place.botName}`}
          items={open.word === 'bot' ? botRows : projectRows}
          onClose={close}
        />
      )}
    </>
  );
}
