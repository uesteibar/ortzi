import type { Locator } from '@playwright/test';
import type { SessionCounts } from '../src/core/types';
import { botRow, bots, expect, test } from './harness';
import { changeRoster } from './marks';

const box = async (locator: Locator) => (await locator.boundingBox())!;
const number = (row: Locator) => row.locator('.num');

test('a tile shows the sign of the bot chat low on the avatar and the number of sessions at top right', async ({
  app,
}) => {
  const orbit = botRow(app, 'Orbit');
  await expect(orbit).toHaveAccessibleName(/Bot chat: unread\. Sessions · 1 needs you/);

  const tile = await box(orbit);
  const sign = await box(orbit.locator('.capsule'));
  const sessions = await box(number(orbit));
  const middle = { x: tile.x + tile.width / 2, y: tile.y + tile.height / 2 };
  expect(sign.x).toBeGreaterThan(middle.x);
  expect(sign.y).toBeGreaterThan(middle.y);
  expect(sessions.x).toBeGreaterThan(middle.x);
  // The two never merge.
  expect(sessions.y + sessions.height).toBeLessThan(sign.y);
  await expect(number(orbit)).toHaveText('1');
});

test('the number says only the strongest thing of the sessions', async ({ page, app, core }) => {
  const roster = await changeRoster(page, core);
  await app.reload();
  await expect(botRow(app, 'Orbit')).toBeVisible();
  const set = (marks: Omit<SessionCounts, 'total'>) =>
    roster.send((next) => {
      Object.assign(next.bots.find((bot) => bot.id === 'orbit')!.sessions, marks);
    });
  const shown = number(botRow(app, 'Orbit'));

  set({ needsYou: 2, working: 1, unread: 3 });
  await expect(shown).toHaveText('2');
  await expect(shown).toHaveAttribute('data-k', 'needs');
  // Work comes before the unread, and shows no number.
  set({ needsYou: 0, working: 1, unread: 3 });
  await expect(shown).toHaveAttribute('data-k', 'work');
  await expect(shown).toHaveText('');
  await expect(shown).toBeVisible();
  // The work ends, and the number is back.
  set({ needsYou: 0, working: 0, unread: 3 });
  await expect(shown).toHaveText('3');
  await expect(shown).toHaveAttribute('data-k', 'unread');
  set({ needsYou: 0, working: 0, unread: 0 });
  await expect(shown).toHaveCount(0);
});

test('the dots of work breathe, bare but for a white ground on the rail, and stand still with reduced motion', async ({ page, app, core }) => {
  const roster = await changeRoster(page, core);
  await app.reload();
  await expect(botRow(app, 'Orbit')).toBeVisible();
  roster.send((next) => {
    Object.assign(next.bots.find((bot) => bot.id === 'orbit')!.sessions, { needsYou: 0, working: 1, unread: 3 });
  });
  const shown = number(botRow(app, 'Orbit'));
  await expect(shown).toHaveAttribute('data-k', 'work');
  const opacity = () => shown.locator('i').first().evaluate((dot) => Number(getComputedStyle(dot).opacity));
  const ground = () => shown.evaluate((mark) => getComputedStyle(mark).backgroundColor);

  // On the rail the mark sits on the picture.
  expect(await ground()).toBe('rgb(255, 255, 255)');
  await app.keyboard.press('Meta+b');
  await expect.poll(ground).toBe('rgba(0, 0, 0, 0)');

  await expect.poll(opacity, { intervals: [100] }).toBeLessThan(0.8);
  await app.emulateMedia({ reducedMotion: 'reduce' });
  await expect.poll(opacity).toBe(1);
  // A whole low of the breath would fall in this time.
  for (let i = 0; i < 8; i += 1) {
    await app.waitForTimeout(100);
    expect(await opacity()).toBe(1);
  }
});

test('⌘B shows names, remembers it, and Ctrl+B goes back', async ({ app }) => {
  const column = bots(app);
  await expect.poll(async () => (await box(column)).width).toBe(80);

  await app.keyboard.press('Meta+b');
  await expect.poll(async () => (await box(column)).width).toBe(272);
  await expect(botRow(app, 'Orbit').getByText('Orbit', { exact: true })).toBeVisible();

  await app.reload();
  await expect.poll(async () => (await box(column)).width).toBe(272);
  await app.keyboard.press('Control+b');
  await expect.poll(async () => (await box(column)).width).toBe(80);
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

test('a long name leaves room for the pin, the number and the time', async ({ page, app, core }) => {
  const roster = await changeRoster(page, core);
  await app.keyboard.press('Meta+b');
  await app.reload();
  await expect(botRow(app, 'Orbit')).toBeVisible();
  const NAME = 'The keeper of every lighthouse on the northern coast';
  roster.send((next) => {
    const bot = next.bots.find((one) => one.id === 'orbit')!;
    Object.assign(bot, { name: NAME, pinned: true });
  });
  const row = botRow(app, NAME);
  const parts = [row.locator('.bn'), row.locator('.pin'), number(row), row.locator('.bat')];
  let end = (await box(row)).x;
  for (const part of parts) {
    const at = await box(part);
    expect(at.x).toBeGreaterThanOrEqual(end);
    end = at.x + at.width;
  }
  const edge = await box(row);
  expect(end).toBeLessThanOrEqual(edge.x + edge.width);
});
