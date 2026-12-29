import { ChevronRight, PanelLeft, Plus } from 'lucide-react';
import { memo } from 'react';
import type { Face as FaceValue } from '../../core/types';
import { scrollToProject } from '../column/Jump';
import { setColumnClosed } from '../column/useColumn';
import { useCore, useCoreStore } from '../core';
import { Face } from '../Face';
import { chord } from '../keys';
import { newSessionTip } from '../newSession';
import { usePrefs } from '../prefs';
import { hasSessions } from '../roster';

export const Toggle = memo(function Toggle({ botId, name, off }: { botId: string; name: string; off: boolean }) {
  return (
    <button
      type="button"
      className="ib tog"
      aria-pressed={!off}
      aria-label={`${off ? 'Show' : 'Hide'} the sessions of ${name}`}
      title={`${off ? 'Show' : 'Hide'} sessions (${chord('\\')})`}
      onClick={() => setColumnClosed(botId, !off)}
    >
      <PanelLeft size={18} />
    </button>
  );
});

function openAt(botId: string, projectId: string | null) {
  setColumnClosed(botId, false);
  const list = document.querySelector<HTMLElement>('.c2list');
  if (list && projectId !== null) scrollToProject(list, projectId, 'auto');
}

export function ChatHead() {
  const store = useCoreStore();
  const botId = useCore((s) => s.conversation?.botId);
  const name = useCore((s) => s.conversation?.botName ?? '');
  const face = useCore((s): FaceValue | undefined => s.conversation?.face);
  const botChat = useCore((s) => s.conversation?.kind === 'botChat');
  const title = useCore((s) => s.conversation?.title ?? '');
  const projectId = useCore((s) => s.conversation?.projectId ?? null);
  const projectName = useCore((s) => s.conversation?.projectName ?? null);
  const has = useCore((s) => {
    const bot = s.roster?.bots.find((b) => b.id === s.conversation?.botId);
    return !!bot && hasSessions(bot);
  });
  const closed = usePrefs((p) => !!(botId && p.closed[botId]));
  if (!botId || !face) return <header className="chead" />;
  // Closed by choice. Then the header carries the way back.
  const off = has && closed;

  return (
    <header className="chead">
      {has && <Toggle botId={botId} name={name} off={off} />}
      <span className={`hface${has ? '' : ' lone'}`}>
        <Face face={face} size={24} />
      </span>
      <div className="ctitle">
        {off ? (
          <>
            <nav className="crumbs" aria-label="Breadcrumb">
              <button type="button" className="crumb" onClick={() => openAt(botId, null)}>
                {name}
              </button>
              <ChevronRight size={13} />
              {projectName !== null && (
                <>
                  <button type="button" className="crumb" onClick={() => openAt(botId, projectId)}>
                    {projectName}
                  </button>
                  <ChevronRight size={13} />
                </>
              )}
            </nav>
            <h1 className="ct cut">{title}</h1>
          </>
        ) : (
          <>
            <h1 className="ct cut">{botChat ? name : title}</h1>
            {botChat && <span className="csub cut">Bot chat</span>}
          </>
        )}
      </div>
      {!has && botChat && (
        <button
          type="button"
          className="btn btn-s newbtn"
          title={newSessionTip(name, true)}
          onClick={() => void store.startDraft({ botId, projectId: null })}
        >
          <Plus size={15} />
          New session
        </button>
      )}
    </header>
  );
}
