import type { Page } from '@playwright/test';
import type { ModelList } from '../src/core/types';
import { botRow, expect, test } from './harness';

const chip = (app: Page) => app.getByTitle('Model and effort');
const picker = (app: Page) => app.getByRole('dialog', { name: 'Model and effort' });
const search = (app: Page) => picker(app).getByRole('textbox', { name: 'Search models' });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const title = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });

async function orbit(app: Page) {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
}

test('the picker lists models by provider and picks a match with Enter', async ({ app }) => {
  await orbit(app);
  await chip(app).click();
  await expect(search(app)).toBeFocused();
  await expect(picker(app).locator('.pm-h').first()).toHaveText('Anthropic');
  await expect(picker(app).locator('.pm.sel')).toHaveCount(0);
  await expect(picker(app).getByRole('option', { selected: true }).first()).toBeVisible();
  await expect(picker(app).getByRole('group', { name: 'Effort' })).toBeInViewport();
  const box = (await picker(app).boundingBox())!;
  expect(box.height).toBeLessThanOrEqual(420);

  await app.keyboard.type('son');
  await expect(picker(app).locator('.pm-h')).toHaveCount(0);
  await expect(picker(app).locator('.pm.sel')).toContainText('Sonnet 5.6');
  await app.keyboard.press('Enter');

  await expect(picker(app)).toBeHidden();
  await expect(chip(app)).toContainText('Sonnet 5.6');
  await expect(field(app)).toBeFocused();
});

test('a query without a match says so, and Esc clears it before it closes', async ({ app }) => {
  await orbit(app);
  await chip(app).click();
  await app.keyboard.type('zzz');
  await expect(picker(app).getByText('No model matches “zzz”')).toBeVisible();

  await app.keyboard.press('Escape');
  await expect(search(app)).toHaveValue('');
  await expect(picker(app).locator('.pm-h').first()).toHaveText('Anthropic');

  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('the effort changes on the chip and the picker stays open', async ({ app }) => {
  await orbit(app);
  await chip(app).click();
  const effort = picker(app).getByRole('group', { name: 'Effort' });
  await effort.getByRole('button', { name: 'Low' }).click();
  await expect(chip(app)).toContainText('· Low');
  await expect(effort.getByRole('button', { name: 'Low' })).toHaveAttribute('aria-pressed', 'true');
  await expect(picker(app)).toBeVisible();
});

test('a draft keeps its model and effort for the first message', async ({ app }) => {
  await orbit(app);
  await app.keyboard.press('Alt+n');
  await expect(title(app)).toHaveText('New session');
  await chip(app).click();
  await picker(app).getByRole('group', { name: 'Effort' }).getByText('Medium').click();
  await search(app).fill('son');
  await picker(app).getByRole('option', { name: /Sonnet 5\.6/ }).click();
  await expect(chip(app)).toHaveText('Sonnet 5.6 · Medium');

  await field(app).fill('Count the open issues');
  await field(app).press('Enter');
  await expect(title(app)).toHaveText('Count the open issues');
  await expect(chip(app)).toHaveText('Sonnet 5.6 · Medium');
});

const BORROWED = 'Only of Juno';

interface ListCall {
  id: number;
  method: string;
  params?: { botId?: string; conversationId?: string };
}

test('the picker of one bot does not list what only another bot has', async ({ app, core }) => {
  // The fixture offers every model to every bot. This stands in for a gateway where Juno has one of
  // its own: the list of Juno, and the list of every bot, have it.
  await app.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    const withIt = new Set<number>();
    socket.onMessage((message) => {
      const { id, method, params } = JSON.parse(String(message)) as ListCall;
      const { botId, conversationId } = params ?? {};
      const juno = botId === 'juno' || conversationId === 'c_juno';
      if (method === 'models' && (juno || (!botId && !conversationId))) withIt.add(id);
      server.send(message);
    });
    server.onMessage((message) => {
      const answer = JSON.parse(String(message)) as { id: number; result: ModelList };
      if (withIt.has(answer.id)) {
        const [group] = answer.result.groups;
        group!.models.push({ ...group!.models[0]!, id: 'own-of-juno', name: BORROWED });
      }
      socket.send(JSON.stringify(answer));
    });
  });
  await app.reload();
  const options = picker(app).getByRole('option');
  const borrowed = options.filter({ hasText: BORROWED });

  await botRow(app, 'Juno').click();
  await chip(app).click();
  await expect(borrowed).toHaveCount(1);
  await app.keyboard.press('Escape');

  await orbit(app);
  await chip(app).click();
  await expect(options.first()).toBeVisible();
  await expect(borrowed).toHaveCount(0);
  await app.keyboard.press('Escape');

  // A draft has no conversation yet: its bot says whose list it is.
  await app.keyboard.press('Alt+n');
  await expect(app.getByRole('main').locator('.say')).toContainText('Orbit');
  await chip(app).click();
  await expect(options.first()).toBeVisible();
  await expect(borrowed).toHaveCount(0);
});
