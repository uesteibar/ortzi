import type { BotRow, PlaceRef } from '../core/types';

/** The place of a draft that changes its bot: the project of the same name, else no project. */
export function placeWithBot(bot: BotRow, projectName: string | null): PlaceRef {
  const same = bot.projects.find((p) => p.id !== null && p.name === projectName);
  return { botId: bot.id, projectId: same?.id ?? null };
}
