// Lookups in the roster. Every list in it is already in display order.
import type { CoreState } from '../core/store';
import type { BotRow, PlaceRef, Roster, SessionCounts } from '../core/types';

export function botOf(roster: Roster | null, conversationId: string | null): BotRow | undefined {
  return roster?.bots.find(
    (bot) =>
      bot.chat.conversationId === conversationId ||
      bot.projects.some((p) => p.sessions.some((s) => s.conversationId === conversationId)),
  );
}

/** It has a session or a project, maybe an empty one: then there is a column to show them. */
export const hasColumn = (bot: BotRow) => bot.projects.length > 0;

/**
 * The bot on screen: that of the draft, else that of the open conversation. An archived session is
 * in no list of the roster: then the conversation says whose it is.
 */
export function shownBot({ roster, openId, draft, conversation }: CoreState): BotRow | undefined {
  const byId = (id?: string) => roster?.bots.find((bot) => bot.id === id);
  if (draft) return byId(draft.place.botId);
  return botOf(roster, openId) ?? (openId === null ? undefined : byId(conversation?.botId));
}

export const sessionRow = (roster: Roster | null, conversationId: string) =>
  roster?.bots
    .flatMap((bot) => bot.projects)
    .flatMap((project) => project.sessions)
    .find((session) => session.conversationId === conversationId);

/** Where a session is. `undefined` for a bot chat and for what the roster does not hold. */
export function placeOf(roster: Roster | null, conversationId: string): PlaceRef | undefined {
  for (const bot of roster?.bots ?? []) {
    const project = bot.projects.find((p) =>
      p.sessions.some((s) => s.conversationId === conversationId),
    );
    if (project) return { botId: bot.id, projectId: project.id };
  }
  return undefined;
}

/** What happens in a bot's sessions, in words. Empty when nothing does. */
export function sessionsLine({ needsYou, working, unread }: SessionCounts): string {
  const parts = [
    needsYou && `${needsYou} ${needsYou === 1 ? 'needs you' : 'need you'}`,
    working && `${working} working`,
    unread && `${unread} unread`,
  ].filter(Boolean);
  return parts.length ? `Sessions · ${parts.join(' · ')}` : '';
}
