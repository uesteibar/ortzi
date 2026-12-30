// Pinned sessions, and archived ones: opened from the finder and restored.
import type { Page } from '@playwright/test';
import { botRow, bots, expect, test } from './harness';

const main = (app: Page) => app.getByRole('main');
const title = (app: Page) => main(app).getByRole('heading', { level: 1 });
const composer = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const meridian = (app: Page) => sessions(app).getByRole('region', { name: 'Meridian' });
const section = (app: Page) => bots(app).getByRole('region', { name: 'Pinned' });
const titles = (app: Page) => section(app).locator('.srow .st');
const finder = (app: Page) => app.getByRole('dialog', { name: 'Search' });

const asList = (app: Page) => app.getByRole('button', { name: 'Show the bots as a list' }).click();

async function choose(app: Page, label: string) {
  await app.getByRole('menu').getByRole('menuitem', { name: label }).click();
  await expect(app.getByRole('menu')).toHaveCount(0);
}

/** A session of Orbit that is not pinned yet. */
async function orbitSession(app: Page) {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
  const row = meridian(app).locator('.srow', { hasText: 'MER-366' });
  return { row, pin: row.getByRole('img', { name: 'Pinned' }) };
}

test('the pinned sessions of all bots stand over the bots in list mode', async ({ app }) => {
  // The rail is the default, and it has no room for them.
  await expect(section(app)).toHaveCount(0);
  await asList(app);
  await expect(titles(app)).toHaveText(['Shaping', 'Weekend in Lisbon']);

  await section(app).locator('.srow', { hasText: 'Weekend in Lisbon' }).click();
  await expect(title(app)).toHaveText('Weekend in Lisbon');
  await expect(botRow(app, 'Juno')).toHaveAttribute('aria-current', 'page');
});

test('a right click pins and unpins, and the section goes with the last pin', async ({ app }) => {
  await asList(app);
  const { row, pin } = await orbitSession(app);
  await expect(pin).toHaveCount(0);

  await row.click({ button: 'right' });
  await choose(app, 'Pin to top');
  await expect(pin).toHaveCount(1);
  // It stays in its project, and stands in the section too.
  await expect(titles(app)).toHaveText(['Shaping', /MER-366/, 'Weekend in Lisbon']);

  for (const name of ['MER-366', 'Shaping', 'Weekend in Lisbon']) {
    await section(app).locator('.srow', { hasText: name }).click({ button: 'right' });
    await choose(app, 'Unpin');
    await expect(section(app).locator('.srow', { hasText: name })).toHaveCount(0);
  }
  await expect(section(app)).toHaveCount(0);
  await expect(pin).toHaveCount(0);
});

test('P pins and unpins the focused session, and the row keeps three caps', async ({ app }) => {
  const { row, pin } = await orbitSession(app);
  await row.focus();
  await app.keyboard.press('Shift+Tab');
  await app.keyboard.press('Tab');
  await expect(row).toBeFocused();
  await expect(row.locator('.rkeys kbd:visible')).toHaveCount(3);

  await app.keyboard.press('p');
  await expect(pin).toHaveCount(1);
  await app.keyboard.press('p');
  await expect(pin).toHaveCount(0);
});

test('the title over the chat pins the open session', async ({ app }) => {
  const { row, pin } = await orbitSession(app);
  await row.click();
  await title(app).getByText('MER-366').click({ button: 'right' });
  await choose(app, 'Pin to top');
  await expect(pin).toHaveCount(1);
  await title(app).getByText('MER-366').click({ button: 'right' });
  await choose(app, 'Unpin');
  await expect(pin).toHaveCount(0);
});

test('a pinned row is renamed in its own place', async ({ app }) => {
  await asList(app);
  await botRow(app, 'Orbit').click();
  await section(app).locator('.srow', { hasText: 'Shaping' }).click({ button: 'right' });
  await choose(app, 'Rename');

  const field = app.getByRole('textbox', { name: 'Session title' });
  await expect(field).toHaveCount(1);
  await expect(section(app).getByRole('textbox')).toBeFocused();
  await field.fill('Shaping, part two');
  await app.keyboard.press('Enter');
  await expect(titles(app)).toHaveText(['Shaping, part two', 'Weekend in Lisbon']);
});

test('E on a pinned row archives it, goes to the next one, and Undo restores', async ({ app }) => {
  await asList(app);
  await botRow(app, 'Orbit').click();
  const row = section(app).locator('.srow', { hasText: 'Shaping' });
  await row.focus();
  await app.keyboard.press('e');
  await expect(titles(app)).toHaveText(['Weekend in Lisbon']);
  await expect(section(app).locator('.srow:focus')).toHaveCount(1);

  await app.keyboard.press('Control+z');
  await expect(titles(app)).toHaveText(['Shaping', 'Weekend in Lisbon']);
});

test('the finder opens an archived session, and Restore gives it back', async ({ app }) => {
  await asList(app);
  await app.keyboard.press('Control+k');
  await app.keyboard.type('MER-90');
  await finder(app).getByRole('option', { name: /Push notifications.*Archived/ }).click();

  await expect(finder(app)).toHaveCount(0);
  await expect(title(app)).toContainText('MER-90 · Push notifications');
  await expect(main(app)).toContainText('Send a push when a session waits for an answer.');
  await expect(main(app).getByText('Archived', { exact: true })).toBeVisible();
  await expect(composer(app)).toHaveCount(0);
  // It is still in its bot, and in no list.
  await expect(botRow(app, 'Orbit')).toHaveAttribute('aria-current', 'page');
  await expect(sessions(app).locator('.srow', { hasText: 'MER-90' })).toHaveCount(0);
  await expect(section(app).locator('.srow', { hasText: 'MER-90' })).toHaveCount(0);

  await main(app).getByRole('button', { name: 'Restore' }).click();
  await expect(composer(app)).toBeVisible();
  await expect(main(app).getByRole('button', { name: 'Restore' })).toHaveCount(0);
  await expect(meridian(app).locator('.srow', { hasText: 'MER-90' })).toBeVisible();
  // It was pinned before it was archived.
  await expect(section(app).locator('.srow', { hasText: 'MER-90' })).toBeVisible();
});

test('↵ in the finder opens an archived session', async ({ app }) => {
  await app.keyboard.press('Control+k');
  await app.keyboard.type('MER-90 · Push');
  const option = finder(app).getByRole('option', { name: /Push notifications.*Archived/ });
  await expect(option).toHaveAttribute('aria-selected', 'true');
  await app.keyboard.press('Enter');
  await expect(main(app).getByRole('button', { name: 'Restore' })).toBeVisible();
});
