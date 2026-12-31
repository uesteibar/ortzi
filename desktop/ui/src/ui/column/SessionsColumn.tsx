// Column 2: the selected bot, its bot chat, a filter, then every project and session.
import { Funnel, Plus } from 'lucide-react';
import { useRef, useState } from 'react';
import { useCore, useCoreStore } from '../core';
import { Avatar } from '../Avatar';
import { dragStrip } from '../frame';
import { newSessionTip } from '../newSession';
import { useEscape } from '../useEscape';
import { Jump } from './Jump';
import { ProjectGroup } from './ProjectGroup';
import { BotChatEntry } from './Rows';
import { useColumn } from './useColumn';

function Panel({ botId }: { botId: string }) {
  const store = useCoreStore();
  const bot = useCore((s) => s.roster?.bots.find((b) => b.id === botId));
  const here = useCore(
    (s) => s.conversation?.botId === botId && s.conversation.projectId === null,
  );
  const [filter, setFilter] = useState('');
  const list = useRef<HTMLDivElement>(null);
  const query = filter.trim().toLowerCase();
  useEscape(filter !== '', () => setFilter(''));
  if (!bot) return null;

  const matches =
    !query ||
    bot.projects.some(
      (p) =>
        p.name.toLowerCase().includes(query) ||
        p.sessions.some((s) => s.title.toLowerCase().includes(query)),
    );
  return (
    <div className="c2in">
      <div className="c2head" {...dragStrip}>
        <Avatar face={bot.face} size={28} />
        <h2 className="cut">{bot.name}</h2>
        <button
          type="button"
          className="ib"
          aria-label={`New session in ${bot.name}`}
          title={newSessionTip(bot.name, here)}
          onClick={() => void store.startDraft({ botId, projectId: null })}
        >
          <Plus size={18} />
        </button>
      </div>
      <div className="c2pin">
        <BotChatEntry chat={bot.chat} />
        <label className="filter">
          <Funnel size={14} />
          <input
            type="text"
            data-filter=""
            placeholder="Filter sessions"
            aria-label="Filter sessions"
            autoComplete="off"
            spellCheck={false}
            value={filter}
            onChange={(e) => {
              setFilter(e.target.value);
              list.current?.scrollTo({ top: 0 });
            }}
          />
        </label>
      </div>
      <div className="c2list" ref={list}>
        {bot.projects.map((project) => (
          <ProjectGroup
            key={project.id ?? ''}
            botId={bot.id}
            botName={bot.name}
            project={project}
            query={query}
          />
        ))}
        {!matches && <p className="empty">No session matches “{filter.trim()}”.</p>}
      </div>
      <Jump list={list} filtering={query !== ''} />
    </div>
  );
}

export function SessionsColumn() {
  const { botId, has, off } = useColumn();
  // A bot with nothing to list has no column: what was there slides out as it is.
  const [shown, setShown] = useState(botId);
  if (has && botId !== shown) setShown(botId);
  return (
    <aside className="col2" aria-label="Sessions" data-column="sessions" inert={off}>
      {shown && <Panel key={shown} botId={shown} />}
    </aside>
  );
}
