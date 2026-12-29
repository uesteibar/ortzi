import { botRow, expect, test } from './harness';

const box = async (locator: import('@playwright/test').Locator) => (await locator.boundingBox())!;

test("a face shows its bot chat at top right and its sessions at bottom right", async ({ app }) => {
  const orbit = botRow(app, 'Orbit');
  await expect(orbit).toHaveAccessibleName(/Bot chat: unread\. Sessions · 1 needs you/);

  const top = orbit.locator('.rm-top');
  const bottom = orbit.locator('.rm-bot');
  await expect(top).toBeVisible();
  await expect(bottom).toBeVisible();

  const face = await box(orbit.locator('.face'));
  const unread = await box(top);
  const sessions = await box(bottom);
  const centre = { x: face.x + face.width / 2, y: face.y + face.height / 2 };
  expect(unread.x).toBeGreaterThan(centre.x);
  expect(unread.y).toBeLessThan(centre.y);
  expect(sessions.x).toBeGreaterThan(centre.x);
  expect(sessions.y).toBeGreaterThan(centre.y);
  // The two never merge and never look the same.
  expect(sessions.width).toBeLessThan(unread.width);
  const colour = (l: typeof top) => l.evaluate((n) => getComputedStyle(n).backgroundColor);
  expect(await colour(bottom)).not.toBe(await colour(top));
});

test('⌘B shows names, remembers it, and Ctrl+B goes back', async ({ app }) => {
  const column = app.getByRole('navigation', { name: 'Bots' });
  await expect.poll(async () => (await box(column)).width).toBe(72);

  await app.keyboard.press('Meta+b');
  await expect.poll(async () => (await box(column)).width).toBe(248);
  await expect(botRow(app, 'Orbit').getByText('Orbit', { exact: true })).toBeVisible();

  await app.reload();
  await expect.poll(async () => (await box(column)).width).toBe(248);
  await app.keyboard.press('Control+b');
  await expect.poll(async () => (await box(column)).width).toBe(72);
});

test('another bot explains itself on hover', async ({ app }) => {
  // The bot on screen has no card.
  await botRow(app, 'Juno').click();
  await botRow(app, 'Orbit').hover();
  const card = app.getByRole('tooltip');
  await expect(card).toContainText('Orbit');
  await expect(card).toContainText('Sessions · 1 needs you · 2 working · 1 unread');
  await app.mouse.move(700, 400);
  await expect(card).toBeHidden();
});
