import { memo, useLayoutEffect, useRef } from 'react';
import type { BotChatRow, SessionRow } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { when } from '../format';
import { Mark, MARK_CLASS } from '../Mark';
import { useNow } from '../useNow';

/** Room a sticky project header takes at the top of the list. */
const HEADER_PX = 30;

/** Selection, and bringing the selected row into sight when it is out of it. */
function useRow(conversationId: string) {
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
    props: {
      type: 'button' as const,
      ref: element,
      'data-row': '',
      'aria-current': selected ? ('page' as const) : undefined,
    },
  };
}

/** The pinned bot chat: two lines, because the rail shows no preview. */
export const BotChatEntry = memo(function BotChatEntry({ chat }: { chat: BotChatRow }) {
  const store = useCoreStore();
  const { selected, props } = useRow(chat.conversationId);
  const time = useNow((now) => when(chat.timeMs, now));
  return (
    <button
      {...props}
      className={`navrow srow bcrow${selected ? ' on' : ''}`}
      data-mark={MARK_CLASS[chat.mark]}
      onClick={() => store.open(chat.conversationId)}
    >
      <Mark mark={chat.mark} />
      <span className="bc-t">
        <span className="b1">
          <span className="st cut">Bot chat</span>
          <span className="sat">{time}</span>
        </span>
        <span className="bc-p cut">{chat.preview}</span>
      </span>
    </button>
  );
});

export const SessionEntry = memo(function SessionEntry({ row }: { row: SessionRow }) {
  const store = useCoreStore();
  const { selected, props } = useRow(row.conversationId);
  const time = useNow((now) => when(row.timeMs, now));
  return (
    <button
      {...props}
      className={`navrow srow${selected ? ' on' : ''}`}
      data-mark={MARK_CLASS[row.mark]}
      onClick={() => store.open(row.conversationId)}
    >
      <Mark mark={row.mark} />
      <span className="st cut">{row.title}</span>
      <span className="sat">{time}</span>
    </button>
  );
});
