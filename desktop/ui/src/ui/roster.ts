// Lookups in the roster. Every list in it is already in display order.
import type { BotRow, Roster, SessionCounts } from '../core/types';

export function botOf(roster: Roster | null, conversationId: string | null): BotRow | undefined {
  return roster?.bots.find(
    (bot) =>
      bot.chat.conversationId === conversationId ||
      bot.projects.some((p) => p.sessions.some((s) => s.conversationId === conversationId)),
  );
}

export const hasSessions = (bot: BotRow) => bot.projects.length > 0;

/** What happens in a bot's sessions, in words. Empty when nothing does. */
export function sessionsLine({ needsYou, working, unread }: SessionCounts): string {
  const parts = [
    needsYou && `${needsYou} ${needsYou === 1 ? 'needs you' : 'need you'}`,
    working && `${working} working`,
    unread && `${unread} unread`,
  ].filter(Boolean);
  return parts.length ? `Sessions · ${parts.join(' · ')}` : '';
}
