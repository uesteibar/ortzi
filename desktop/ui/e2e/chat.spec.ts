import type { Page } from '@playwright/test';
import { botRow, expect, runningReplyIn, test } from './harness';

/** s_mer378: a turn runs, with a steer and a queued message. */
async function openRunning(app: Page) {
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-378/ })
    .click();
  await expect(app.getByRole('group', { name: 'Queued messages' })).toBeVisible();
  await runningReplyIn(app);
}

const main = (app: Page) => app.getByRole('main');
const field = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const top = async (locator: import('@playwright/test').Locator) =>
  (await locator.boundingBox())!.y;

test('a steer stays where it was typed, between the old reply and the new one', async ({ app }) => {
  await openRunning(app);
  const replies = main(app).locator('.row.bot');
  const before = await replies.count();
  const old = (await replies.last().locator('.body').innerText()).split('\n')[0]!;

  await field(app).fill('Name the flag mer_filters.');
  await expect(main(app)).toContainText('↵ steer');
  await field(app).press('Enter');
  await expect(field(app)).toHaveValue('');

  const oldReply = replies.filter({ hasText: old }).last();
  const steer = main(app).locator('.row.me.steer').filter({ hasText: 'Name the flag mer_filters.' });
  // The reply to this steer is the one that was not there before.
  await expect(replies).toHaveCount(before + 1);
  const newReply = replies.last();
  const status = main(app).locator('.status');
  await expect(newReply).toContainText('the rest of the plan as it is.');
  await expect(steer).toBeVisible();
  await expect(status).toBeVisible();

  const order = [await top(oldReply), await top(steer), await top(newReply), await top(status)];
  expect(order).toEqual(order.toSorted((a, b) => a - b));
});

test('a queued message waits in the tray; Stop holds it and Resume sends it', async ({ app }) => {
  await openRunning(app);
  const queued = 'When it is green, open the pull request.';
  const bubbles = main(app).locator('.row.me');
  await expect(app.getByRole('group', { name: 'Queued messages' })).toContainText(queued);
  await expect(bubbles.filter({ hasText: queued })).toHaveCount(0);

  await main(app).getByRole('button', { name: 'Stop', exact: true }).click();
  const held = app.getByRole('group', { name: 'Queue held' });
  await expect(held).toContainText(queued);
  await expect(main(app).locator('.status')).toBeHidden();
  await expect(bubbles.filter({ hasText: queued })).toHaveCount(0);

  await held.getByRole('button', { name: 'Resume' }).click();
  await expect(bubbles.filter({ hasText: queued })).toHaveCount(1);
  await expect(held).toBeHidden();
});

test('a queued message is edited in place and removed', async ({ app }) => {
  await openRunning(app);
  const tray = app.getByRole('group', { name: 'Queued messages' });
  await field(app).fill('an unsent draft');
  await tray.getByRole('button', { name: 'Edit the queued message' }).click();
  await expect(field(app)).toHaveValue('When it is green, open the pull request.');
  await field(app).fill('Open a draft pull request.');
  await field(app).press('Enter');
  await expect(tray).toContainText('Open a draft pull request.');
  await expect(field(app)).toHaveValue('an unsent draft');

  await tray.getByRole('button', { name: 'Remove the queued message' }).click();
  await expect(tray).toBeHidden();
});

test('a message starts a turn and the reply arrives', async ({ app }) => {
  await botRow(app, 'Civic').click();
  await expect(app.getByRole('heading', { name: 'Civic' })).toBeVisible();
  await field(app).fill('Say hello');
  await field(app).press('Enter');
  await expect(main(app).locator('.row.me').last()).toContainText('Say hello');
  await expect(main(app).locator('.status')).toBeVisible();
  await expect(main(app).locator('.row.bot').last()).toBeVisible();
  await expect(main(app).locator('.status')).toBeHidden({ timeout: 15_000 });
});

test('a fenced block in his message is a block of code, without its fence', async ({ app }) => {
  await botRow(app, 'Civic').click();
  await expect(field(app)).toHaveAttribute('placeholder', 'Message Civic');
  const code = `harbor publish ${'--site harbor-web '.repeat(8)}\necho \`date\``;
  await field(app).fill(`Run \`this\`:\n\n\`\`\`sh\n${code}\n\`\`\`\nThen tell me.`);
  await field(app).press('Enter');

  const bubble = main(app).locator('.row.me .bubble').last();
  await expect(bubble.locator('pre')).toHaveText(code, { useInnerText: true });
  await expect(bubble.locator('code').first()).toHaveText('this');
  await expect(bubble).not.toContainText('```');
  // A long line scrolls in the block. The bubble does not grow with it.
  const widths = await bubble.evaluate((node) => {
    const block = node.querySelector('pre')!;
    return { block: block.scrollWidth - block.clientWidth, bubble: node.scrollWidth - node.clientWidth };
  });
  expect(widths.block).toBeGreaterThan(0);
  expect(widths.bubble).toBe(0);
});

test('a turn with nothing to say is a quiet receipt and marks nothing', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const row = app
    .getByRole('complementary', { name: 'Sessions' })
    .locator('.srow', { hasText: 'Quick question about cron' });
  await row.click();
  const silent = app.getByRole('main').locator('.row.receipt', { hasText: 'Stayed silent' });
  await expect(silent).toBeVisible();
  await expect(silent.locator('.bubble, .face, .mk')).toHaveCount(0);
  await expect(row.getByRole('img', { name: 'Unread' })).toHaveCount(0);
});
