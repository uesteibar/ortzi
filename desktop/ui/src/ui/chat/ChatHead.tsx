import { ChevronRight, PanelLeft, PanelRight, Pencil, Plus } from 'lucide-react';
import { memo, useCallback, useState } from 'react';
import type { Face as FaceValue, Pin } from '../../core/types';
import { Avatar } from '../Avatar';
import { scrollToProject } from '../column/Jump';
import { setColumnClosed } from '../column/useColumn';
import { useCore, useCoreStore } from '../core';
import { dragStrip } from '../frame';
import { chord } from '../keys';
import { type At, Menu, MENU_ICON_PX } from '../Menu';
import { newSessionTip } from '../newSession';
import { pinItems } from '../pins';
import { usePrefs } from '../prefs';
import { RenameField } from '../RenameField';
import { HeadSign } from '../ReturnSign';
import { hasColumn } from '../roster';
import { renamingChat, useForgetRename } from '../screen';
import { Tasks } from './Tasks';

export const Toggle = memo(function Toggle({ botId, name, off }: { botId: string; name: string; off: boolean }) {
  const right = usePrefs((p) => p.side === 'right');
  return (
    <button
      type="button"
      className="ib tog"
      aria-pressed={!off}
      aria-label={`${off ? 'Show' : 'Hide'} the sessions of ${name}`}
      title={`${off ? 'Show' : 'Hide'} sessions (${chord('.')})`}
      onClick={() => setColumnClosed(botId, !off)}
    >
      {right ? <PanelRight size={18} /> : <PanelLeft size={18} />}
    </button>
  );
});

function openAt(botId: string, projectId: string | null) {
  setColumnClosed(botId, false);
  const list = document.querySelector<HTMLElement>('.c2list');
  if (list && projectId !== null) scrollToProject(list, projectId, 'auto');
}

interface TitleProps {
  conversationId: string;
  title: string;
  /** A session can be renamed. A bot chat cannot. */
  renamable: boolean;
  pin?: Pin;
}

/** The title over the chat. A right click on a session's offers to pin and to rename it. */
function Title({ conversationId, title, renamable, pin }: TitleProps) {
  const store = useCoreStore();
  const [menu, setMenu] = useState<At | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
  const renaming = renamingChat.useIs(conversationId);
  useForgetRename(renamingChat, conversationId);
  if (renaming) {
    return (
      <RenameField
        conversationId={conversationId}
        title={title}
        onDone={() => renamingChat.set(null)}
      />
    );
  }
  return (
    <>
      <h1
        className="ct cut"
        onContextMenu={(e) => {
          if (!renamable) return;
          e.preventDefault();
          setMenu({ x: e.clientX, y: e.clientY });
        }}
      >
        {title}
      </h1>
      {menu && (
        <Menu
          at={menu}
          onClose={closeMenu}
          items={[
            ...(pin ? pinItems(store, conversationId, pin) : []),
            {
              label: 'Rename',
              lead: <Pencil size={MENU_ICON_PX} />,
              run: () => renamingChat.set(conversationId),
            },
          ]}
        />
      )}
    </>
  );
}

export function ChatHead() {
  const store = useCoreStore();
  const id = useCore((s) => s.conversation?.id ?? '');
  const botId = useCore((s) => s.conversation?.botId);
  const name = useCore((s) => s.conversation?.botName ?? '');
  const face = useCore((s): FaceValue | undefined => s.conversation?.face);
  const botChat = useCore((s) => s.conversation?.kind === 'botChat');
  const title = useCore((s) => s.conversation?.title ?? '');
  const pin = useCore((s) => s.conversation?.pin);
  const projectId = useCore((s) => s.conversation?.projectId ?? null);
  const projectName = useCore((s) => s.conversation?.projectName ?? null);
  const has = useCore((s) => {
    const bot = s.roster?.bots.find((b) => b.id === s.conversation?.botId);
    return !!bot && hasColumn(bot);
  });
  const closed = usePrefs((p) => !!(botId && p.closed[botId]));
  const right = usePrefs((p) => p.side === 'right');
  if (!botId || !face) return <header className="chead" {...dragStrip} />;
  // Closed by choice. Then the header carries the way back.
  const off = has && closed;
  // The button stands beside its column: at the start of the header, or at its end.
  const toggle = has && <Toggle botId={botId} name={name} off={off} />;

  return (
    <header className="chead" {...dragStrip}>
      {!right && toggle}
      <span className={`hface${toggle && !right ? '' : ' lone'}`}>
        <Avatar face={face} size={24} />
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
            <Title key={id} conversationId={id} title={title} renamable={!botChat} pin={pin} />
          </>
        ) : (
          <>
            <Title
              key={id}
              conversationId={id}
              title={botChat ? name : title}
              renamable={!botChat}
              pin={pin}
            />
            {botChat && <span className="csub cut">Bot chat</span>}
          </>
        )}
        <HeadSign />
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
      <Tasks key={id} />
      {right && toggle}
    </header>
  );
}
