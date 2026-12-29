import { useLayoutEffect, useRef } from 'react';
import { useCore } from '../core';
import { when } from '../format';
import { Mark, MARK_LABEL } from '../Mark';
import { PinGlyph } from '../PinGlyph';
import { sessionsLine, shownBot } from '../roster';
import { useNow } from '../useNow';
import type { Card } from './useRailCard';

/** Beside a face of the rail: the name, the preview and the sessions sentence. */
export function RailCard({ card }: { card: Card }) {
  const bot = useCore((s) => s.roster?.bots.find((b) => b.id === card.botId));
  // The selected bot is already named in the column next to it.
  const selected = useCore((s) => shownBot(s)?.id === card.botId);
  const time = useNow((now) => (bot ? when(bot.chat.timeMs, now) : ''));
  const element = useRef<HTMLDivElement>(null);
  const { anchor } = card;

  useLayoutEffect(() => {
    const node = element.current;
    if (!node) return;
    const middle = anchor.top + anchor.height / 2 - node.offsetHeight / 2;
    node.style.left = `${anchor.right + 12}px`;
    node.style.top = `${Math.max(8, Math.min(window.innerHeight - node.offsetHeight - 8, middle))}px`;
  });

  if (!bot || selected) return null;
  const { mark, preview } = bot.chat;
  const elsewhere = sessionsLine(bot.sessions);
  return (
    <div className="rcard" role="tooltip" ref={element}>
      <div className="rc-1">
        <b className="cut">{bot.name}</b>
        {bot.pinned && <PinGlyph />}
        {mark !== 'none' && <Mark mark={mark} />}
        <span className="rc-at">{time}</span>
      </div>
      <p className={`rc-p${mark === 'unread' || mark === 'needsYou' ? ' strong' : ''}`}>{preview}</p>
      {elsewhere && (
        <p className="rc-e">
          {bot.sessions.needsYou > 0 && <span className="mk mk-needs" title={MARK_LABEL.needsYou} />}
          {elsewhere}
        </p>
      )}
    </div>
  );
}
