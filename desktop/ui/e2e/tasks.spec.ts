// What a conversation runs in the background: one line on the composer, and its list.
import type { Page } from '@playwright/test';
import type { Push } from '../src/core/types';
import { botRow, expect, test } from './harness';

/** The fixture's first task ends four seconds after its conversation opens. */
const ENDS = { timeout: 10_000 };

const main = (app: Page) => app.getByRole('main');
const line = (app: Page) => main(app).getByRole('button', { name: /tasks? running$/ });
const list = (app: Page) => main(app).getByRole('list', { name: 'Running tasks' });
const rows = (app: Page) => list(app).getByRole('listitem');

async function openConversation(app: Page) {
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .locator('.srow', { hasText: 'MER-378' })
    .click();
}

test('the line counts the tasks, opens their list and follows a task that ends', async ({ app }) => {
  await openConversation(app);
  await expect(line(app)).toHaveText('2 tasks running');
  await expect(line(app)).toHaveAttribute('aria-expanded', 'false');
  await expect(list(app)).toHaveCount(0);

  await line(app).click();
  await expect(line(app)).toHaveAttribute('aria-expanded', 'true');
  await expect(rows(app)).toHaveCount(2);
  await expect(rows(app).nth(0)).toContainText('cargo test --workspace');
  await expect(rows(app).nth(0)).toContainText(/3m \d\ds/);
  await expect(rows(app).nth(0).getByRole('img', { name: 'Terminal' })).toHaveCount(1);
  await expect(rows(app).nth(1)).toContainText('Check the migration against the old filters');
  await expect(rows(app).nth(1).getByRole('img', { name: 'Agent' })).toHaveCount(1);

  // The transcript ends above the list: its last row is whole.
  const last = main(app).locator('.slot').last();
  await expect
    .poll(async () => {
      const row = (await last.boundingBox())!;
      return (await list(app).boundingBox())!.y - (row.y + row.height);
    })
    .toBeGreaterThanOrEqual(0);

  await expect(line(app)).toHaveText('1 task running', ENDS);
  await expect(rows(app)).toHaveCount(1);
  await expect(rows(app)).toContainText('Check the migration against the old filters');

  await line(app).click();
  await expect(list(app)).toHaveCount(0);
  await expect(line(app)).toHaveAttribute('aria-expanded', 'false');
});

test('the line goes away when nothing runs', async ({ app, core }) => {
  // The fixture's second task does not end, so the core's word that one did becomes "none runs".
  await app.routeWebSocket(core, (socket) => {
    socket.connectToServer().onMessage((message) => {
      const push = JSON.parse(String(message)) as Push;
      if ('event' in push && push.event === 'patch' && push.payload.change.type === 'tasksChanged') {
        push.payload.change.tasks = [];
      }
      socket.send(JSON.stringify(push));
    });
  });
  await app.reload();
  await openConversation(app);
  await line(app).click();
  await expect(rows(app)).toHaveCount(2);

  await expect(line(app)).toHaveCount(0, ENDS);
  await expect(list(app)).toHaveCount(0);
});
