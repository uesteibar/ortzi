import { ChevronRight, Plus } from 'lucide-react';
import { memo, useLayoutEffect, useRef } from 'react';
import type { ProjectRow } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { Mark } from '../Mark';
import { newSessionTip } from '../newSession';
import { foldKey, setPrefs, usePrefs } from '../prefs';
import { RowKeys } from '../RowKeys';
import { SessionEntry } from './Rows';

const FOLD_MS = 180;
const EASE_OUT = 'cubic-bezier(.22, 1, .36, 1)';

/** The rows stay in the page, hidden, so that the height can move. */
function useFold(folded: boolean, hidden: boolean) {
  const element = useRef<HTMLDivElement>(null);
  const was = useRef(folded);
  useLayoutEffect(() => {
    const node = element.current;
    if (!node || was.current === folded) return;
    was.current = folded;
    node.hidden = hidden;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    node.hidden = false;
    node.style.overflow = 'hidden';
    const full = { height: `${node.offsetHeight}px` };
    const none = { height: '0px' };
    const animation = node.animate(folded ? [full, none] : [none, full], {
      duration: FOLD_MS,
      easing: EASE_OUT,
    });
    animation.onfinish = () => {
      node.hidden = hidden;
      node.style.overflow = '';
    };
    return () => animation.cancel();
  }, [folded, hidden]);
  return element;
}

interface Props {
  botId: string;
  botName: string;
  project: ProjectRow;
  /** Lower case. While he filters, nothing is collapsed. */
  query: string;
}

export const ProjectGroup = memo(function ProjectGroup({ botId, botName, project, query }: Props) {
  const store = useCoreStore();
  const here = useCore(
    (s) => s.conversation?.botId === botId && s.conversation.projectId === project.id,
  );
  const key = foldKey(botId, project.id);
  const folded = usePrefs((p) => !!p.folded[key]);
  const shut = !query && folded;
  const rows = useFold(folded, shut);
  const named = !query || project.name.toLowerCase().includes(query);
  const matches = named
    ? project.sessions
    : project.sessions.filter((s) => s.title.toLowerCase().includes(query));
  // An empty project shows too, unless the filter is for something else.
  if (!named && !matches.length) return null;
  const place = project.id === null ? botName : `${botName} › ${project.name}`;
  return (
    <section className="grp" aria-label={project.name} data-project={project.id ?? ''}>
      <div className="ghw">
        <button
          type="button"
          className="gh"
          data-row="project"
          aria-expanded={!shut}
          onClick={() => {
            if (!query) setPrefs((p) => ({ folded: { ...p.folded, [key]: !folded } }));
          }}
        >
          <ChevronRight size={13} />
          <span className="gname cut">{project.name}</span>
          <span className="gcount">{project.count}</span>
          {shut && project.mark !== 'none' && <Mark mark={project.mark} />}
          <RowKeys kind="project" />
        </button>
        <button
          type="button"
          className="gplus"
          aria-label={`New session in ${place}`}
          title={newSessionTip(place, here)}
          onClick={() => void store.startDraft({ botId, projectId: project.id })}
        >
          <Plus size={15} />
        </button>
      </div>
      <div className="grows" ref={rows} hidden={shut}>
        {matches.map((row) => (
          <SessionEntry key={row.conversationId} row={row} />
        ))}
      </div>
    </section>
  );
});
