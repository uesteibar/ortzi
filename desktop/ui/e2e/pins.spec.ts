// Pinning a bot: a right click in the column of bots. The list is kept on the device.
import type { Page } from '@playwright/test';
import { botRow, bots, expect, startCore, test } from './harness';

const order = (page: Page) =>
  bots(page)
    .locator('[data-bot]')
    .evaluateAll((rows) => rows.map((row) => (row as HTMLElement).dataset.bot!));

async function choose(page: Page, bot: string, label: string) {
  await botRow(page, bot).click({ button: 'right' });
  await page.getByRole('menu').getByRole('menuitem', { name: label }).click();
  await expect(page.getByRole('menu')).toHaveCount(0);
}

test('pinned bots go to the top in the order he pinned them, and unpin lets them go', async ({
  app,
}) => {
  // With the names on screen: the glyph stands next to them.
  await app.getByRole('button', { name: 'Show the bots as a list' }).click();
  const before = await order(app);
  const rest = (...pinned: string[]) => before.filter((id) => !pinned.includes(id));

  await choose(app, 'Vesta', 'Pin to top');
  await choose(app, 'Civic', 'Pin to top');
  await expect.poll(() => order(app)).toEqual(['vesta', 'civic', ...rest('vesta', 'civic')]);
  await expect(botRow(app, 'Vesta').getByRole('img', { name: 'Pinned' })).toHaveCount(1);
  await expect(botRow(app, 'Orbit').getByRole('img', { name: 'Pinned' })).toHaveCount(0);

  await choose(app, 'Vesta', 'Unpin');
  await expect.poll(() => order(app)).toEqual(['civic', ...rest('civic')]);
  await expect(botRow(app, 'Vesta').getByRole('img', { name: 'Pinned' })).toHaveCount(0);
});

test('the pins survive a restart of the app', async ({ app, site }) => {
  await choose(app, 'Vesta', 'Pin to top');
  await choose(app, 'Civic', 'Pin to top');
  await expect.poll(async () => (await order(app)).slice(0, 2)).toEqual(['vesta', 'civic']);
  const pinned = await order(app);

  // A new core knows no pins: only what this screen kept can bring them back.
  const restarted = await startCore();
  await app.goto(`${site}/?bridge=${encodeURIComponent(restarted.address)}`);
  await expect.poll(() => order(app)).toEqual(pinned);
  await restarted.stop();
});
