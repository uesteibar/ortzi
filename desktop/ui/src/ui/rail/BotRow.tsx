import { memo, useCallback, useState } from 'react';
import type { BotRow as Bot } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { Face } from '../Face';
import { when } from '../format';
import { chord } from '../keys';
import { Mark, MARK_CLASS, MARK_LABEL } from '../Mark';
import { type At, Menu } from '../Menu';
import { PinGlyph } from '../PinGlyph';
import { pinLabel } from '../pins';
import { setPinned } from '../prefs';
import { sessionsLine, shownBot } from '../roster';
import { RowKeys } from '../RowKeys';
import { useNow } from '../useNow';
import type { CardHandlers } from './useRailCard';

interface Props {
  bot: Bot;
  index: number;
  rail: boolean;
  card: CardHandlers;
}

export const BotRow = memo(function BotRow({ bot, index, rail, card }: Props) {
  const store = useCoreStore();
  const selected = useCore((s) => shownBot(s)?.id === bot.id);
  const { chat, sessions } = bot;
  const elsewhere = sessionsLine(sessions);
  const time = useNow((now) => when(chat.timeMs, now));
  const [menu, setMenu] = useState<At | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
  const pin = {
    label: pinLabel(bot.pinned),
    run() {
      setPinned(bot.id, !bot.pinned);
      store.tellPins();
    },
  };
  const label = [
    `${bot.name}.`,
    bot.pinned && 'Pinned.',
    chat.mark === 'none' ? 'Bot chat.' : `Bot chat: ${MARK_LABEL[chat.mark].toLowerCase()}.`,
    elsewhere && `${elsewhere}.`,
  ]
    .filter(Boolean)
    .join(' ');
  let title: string | undefined;
  if (!rail) title = [elsewhere, chord(String(index + 1))].filter(Boolean).join(' · ');
  // The card does not open over the selected bot, so its face says it in a plain tooltip.
  else if (selected) title = [bot.name, elsewhere].filter(Boolean).join(' · ');

  const row = (
    <button
      type="button"
      className={`navrow brow${selected ? ' on' : ''}`}
      data-row="bot"
      data-bot={bot.id}
      data-mark={MARK_CLASS[chat.mark]}
      aria-current={selected ? 'page' : undefined}
      aria-label={label}
      title={title}
      onClick={() => {
        card.click(bot.id);
        store.open(chat.conversationId);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        card.click(bot.id);
        setMenu({ x: e.clientX, y: e.clientY });
      }}
      onPointerEnter={(e) => card.enter(bot.id, e.currentTarget)}
      onPointerLeave={card.leave}
      onFocus={(e) => card.focus(bot.id, e.currentTarget)}
      onBlur={card.leave}
    >
      <span className="bf">
        <Face face={bot.face} size={44} />
        {chat.mark !== 'none' && <i className="rm rm-top" data-k={MARK_CLASS[chat.mark]} />}
        {(sessions.needsYou > 0 || sessions.working > 0 || sessions.unread > 0) && (
          <i className={`rm rm-bot${sessions.needsYou ? ' att' : ''}`} />
        )}
      </span>
      <span className="bt">
        <span className="b1">
          <b className="bn cut">{bot.name}</b>
          {bot.pinned && <PinGlyph />}
          <span className="bat">{time}</span>
          <RowKeys kind="bot" />
        </span>
        <span className="b2">
          <span className="bp cut">{chat.preview}</span>
          {chat.mark !== 'none' && <Mark mark={chat.mark} />}
        </span>
      </span>
    </button>
  );
  return (
    <>
      {row}
      {menu && <Menu at={menu} onClose={closeMenu} items={[pin]} />}
    </>
  );
});
