import { describe, expect, it } from 'vitest';
import type { BotRow } from '../core/types';
import { placeWithBot } from './place';

const bot = (id: string, projects: [string | null, string][]) =>
  ({ id, projects: projects.map(([projectId, name]) => ({ id: projectId, name })) }) as BotRow;

const juno = bot('juno', [
  ['p-home', 'Home'],
  [null, 'No project'],
]);

describe('placeWithBot', () => {
  it.each([
    ['keeps the project when the bot has one of that name', 'Home', 'p-home'],
    ['falls to no project when it has none', 'Meridian', null],
    ['stays in no project', null, null],
  ])('%s', (_name, projectName, projectId) => {
    expect(placeWithBot(juno, projectName)).toEqual({ botId: 'juno', projectId });
  });
});
