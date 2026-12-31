import { Archive, Pencil } from 'lucide-react';
import { memo, useCallback, useLayoutEffect, useRef, useState } from 'react';
import type { BotChatRow, Face as FaceValue, SessionRow } from '../../core/types';
import { archiveSession, arrive } from '../archive';
import { Avatar } from '../Avatar';
import { useCore, useCoreStore } from '../core';
import { when } from '../format';
import type { RowKind } from '../keymap';
import { Mark, MARK_CLASS } from '../Mark';
import { type At, Menu, MENU_ICON_PX } from '../Menu';
import { PinGlyph } from '../PinGlyph';
import { pinItems } from '../pins';
import { RenameField } from '../RenameField';
import { RowKeys } from '../RowKeys';
import { renamingPinned, renamingRow, useForgetRename } from '../screen';
import { useNow } from '../useNow';

/** Room a sticky project header takes at the top of the list. */
const HEADER_PX = 30;

/** Selection, and bringing the selected row into sight when it is out of it. */
function useRow(conversationId: string, kind: RowKind) {
  const selected = useCore((s) => s.openId === conversationId);
  const element = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    const row = element.current;
    const list = row?.closest('.c2list');
    if (!selected || !row || !list) return;
    const view = list.getBoundingClientRect();
    const at = row.getBoundingClientRect();
    if (at.top < view.top + HEADER_PX || at.bottom > view.bottom) row.scrollIntoView({ block: 'center' });
  }, [selected]);
  return {
    selected,
    element,
    props: {
      type: 'button' as const,
      ref: element,
      'data-row': kind,
      'aria-current': selected ? ('page' as const) : undefined,
    },
  };
}

/** The pinned bot chat: two lines, because the rail shows no preview. */
export const BotChatEntry = memo(function BotChatEntry({ chat }: { chat: BotChatRow }) {
  const store = useCoreStore();
  const { selected, props } = useRow(chat.conversationId, 'botChat');
  const time = useNow((now) => when(chat.timeMs, now));
  return (
    <button
      {...props}
      className={`navrow srow bcrow${selected ? ' on' : ''}`}
      data-mark={MARK_CLASS[chat.mark]}
      data-conversation={chat.conversationId}
      onClick={() => store.open(chat.conversationId)}
    >
      <Mark mark={chat.mark} />
      <span className="bc-t">
        <span className="b1">
          <span className="st cut">Bot chat</span>
          <span className="sat">{time}</span>
          <RowKeys kind="botChat" />
        </span>
        <span className="bc-p cut">{chat.preview}</span>
      </span>
    </button>
  );
});

interface SessionProps {
  row: SessionRow;
  /** Given among the pinned sessions: the row then shows whose session it is. */
  face?: FaceValue;
  /** Given in the rail's panel: the row has its time too, and a press closes the panel. */
  onOpen?: () => void;
}

export const SessionEntry = memo(function SessionEntry({ row, face, onOpen }: SessionProps) {
  const store = useCoreStore();
  const { selected, element, props } = useRow(row.conversationId, 'session');
  const time = useNow((now) => when(row.timeMs, now));
  const [menu, setMenu] = useState<At | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
  const names = face ? renamingPinned : renamingRow;
  const renaming = names.useIs(row.conversationId);
  useForgetRename(names, row.conversationId);
  /** The field had the focus when it closed: the row takes it back. */
  const refocus = useRef(false);
  useLayoutEffect(() => {
    if (renaming || !refocus.current) return;
    refocus.current = false;
    element.current?.focus();
  }, [renaming, element]);
  const allowed = row.archive.allowed && !renaming;
  const className = `navrow srow${selected ? ' on' : ''}`;
  /** Among the pinned sessions the mark stands at the end, as in "Needs you". */
  const endMark = face && row.mark !== 'none' && <Mark mark={row.mark} />;
  return (
    <div
      className={`srw${allowed ? ' can' : ''}`}
      ref={face ? undefined : (box) => arrive(box, row.conversationId)}
      onContextMenu={(e) => {
        // In the field, the menu is the system's own, to copy and paste.
        if (renaming) return;
        e.preventDefault();
        setMenu({ x: e.clientX, y: e.clientY });
      }}
    >
      {renaming ? (
        <div className={face ? `${className} srow-pinned` : className} data-mark={MARK_CLASS[row.mark]}>
          {face ? <Avatar face={face} size={22} /> : <Mark mark={row.mark} />}
          <RenameField
            conversationId={row.conversationId}
            title={row.title}
            onDone={(focused) => {
              refocus.current = focused;
              names.set(null);
            }}
          />
        </div>
      ) : (
        <button
          {...props}
          className={className}
          data-mark={MARK_CLASS[row.mark]}
          data-session={row.conversationId}
          data-pinned={face ? '' : undefined}
          onClick={() => {
            onOpen?.();
            store.open(row.conversationId);
          }}
        >
          {face ? <Avatar face={face} size={22} /> : <Mark mark={row.mark} />}
          <span className="st cut">{row.title}</span>
          {!face && row.pin.pinned && <PinGlyph />}
          {onOpen && endMark}
          {(!face || onOpen) && <span className="sat">{time}</span>}
          <RowKeys kind="session" archivable={row.archive.allowed} />
          {!onOpen && endMark}
        </button>
      )}
      {menu && (
        <Menu
          at={menu}
          onClose={closeMenu}
          items={[
            ...pinItems(store, row.conversationId, row.pin),
            {
              label: 'Rename',
              lead: <Pencil size={MENU_ICON_PX} />,
              run: () => names.set(row.conversationId),
            },
            // Offered always: where it is not allowed, it says why, as `E` does.
            {
              label: 'Archive',
              lead: <Archive size={MENU_ICON_PX} />,
              run: () => void archiveSession(store, row.conversationId),
            },
          ]}
        />
      )}
      {allowed && (
        // For the mouse. The keyboard has E on the row itself.
        <button
          type="button"
          className="arch"
          tabIndex={-1}
          title="Archive (E)"
          aria-label={`Archive ${row.title}`}
          onClick={() => void archiveSession(store, row.conversationId)}
        >
          <Archive size={15} />
        </button>
      )}
    </div>
  );
});
