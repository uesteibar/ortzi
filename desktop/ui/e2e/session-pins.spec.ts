// Pinned sessions, and archived ones: opened from the finder and restored.
import type { Page } from '@playwright/test';
import { botRow, bots, expect, test } from './harness';

const main = (app: Page) => app.getByRole('main');
const title = (app: Page) => main(app).getByRole('heading', { level: 1 });
const composer = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const card = (app: Page) => main(app).getByRole('group', { name: 'Request waiting for you' });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const meridian = (app: Page) => sessions(app).getByRole('region', { name: 'Meridian' });
const section = (app: Page) => bots(app).getByRole('region', { name: 'Pinned' });
const titles = (app: Page) => section(app).locator('.srow .st');
const finder = (app: Page) => app.getByRole('dialog', { name: 'Search' });
const pinsButton = (app: Page) => app.getByRole('button', { name: 'Pinned', exact: true });
const needsButton = (app: Page) => app.getByRole('button', { name: /^Needs you: \d/ });
const pinsPanel = (app: Page) => app.getByRole('dialog', { name: 'Pinned' });
const needsPanel = (app: Page) => app.getByRole('dialog', { name: 'Needs you' });
const panelRow = (app: Page, name: string) => pinsPanel(app).locator('.srow', { hasText: name });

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
  // The rail is the default, and it has no section.
  await expect(section(app)).toHaveCount(0);
  await asList(app);
  await expect(pinsButton(app)).toHaveCount(0);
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

async function askForKey(app: Page) {
  await composer(app).click();
  await app.keyboard.type('ask key');
  await app.keyboard.press('Enter');
  await expect(card(app)).toBeVisible();
}

test('a pinned session that waits for him shows its card', async ({ app }) => {
  await asList(app);
  const row = section(app).locator('.srow', { hasText: 'Weekend in Lisbon' });
  await row.click();
  await expect(title(app)).toHaveText('Weekend in Lisbon');
  await askForKey(app);

  await botRow(app, 'Civic').click();
  await expect(title(app)).toHaveText('Civic');
  await expect(card(app)).toHaveCount(0);
  await row.click();
  await expect(title(app)).toHaveText('Weekend in Lisbon');
  await expect(card(app)).toContainText('needs an API key');
});

test('an archived session shows a card again once it is restored', async ({ app }) => {
  await app.keyboard.press('Control+k');
  await app.keyboard.type('MER-90');
  await finder(app).getByRole('option', { name: /Push notifications.*Archived/ }).click();
  await main(app).getByRole('button', { name: 'Restore' }).click();
  await askForKey(app);
});

test('↵ in the finder opens an archived session', async ({ app }) => {
  await app.keyboard.press('Control+k');
  await app.keyboard.type('MER-90 · Push');
  const option = finder(app).getByRole('option', { name: /Push notifications.*Archived/ });
  await expect(option).toHaveAttribute('aria-selected', 'true');
  await app.keyboard.press('Enter');
  await expect(main(app).getByRole('button', { name: 'Restore' })).toBeVisible();
});

test('the rail has a button under "Needs you" that opens the pinned sessions', async ({ app }) => {
  const under = await needsButton(app).boundingBox();
  const own = await pinsButton(app).boundingBox();
  expect(own!.y).toBeGreaterThanOrEqual(under!.y + under!.height);

  await pinsButton(app).click();
  await expect(pinsPanel(app).locator('.srow .st')).toHaveText(['Shaping', 'Weekend in Lisbon']);
  await expect(panelRow(app, 'Shaping').locator('.sat')).not.toBeEmpty();

  await panelRow(app, 'Weekend in Lisbon').click();
  await expect(pinsPanel(app)).toHaveCount(0);
  await expect(title(app)).toHaveText('Weekend in Lisbon');
  await expect(botRow(app, 'Juno')).toHaveAttribute('aria-current', 'page');
});

test('one panel of the rail is open at a time, and Esc or a press outside closes it', async ({
  app,
}) => {
  await needsButton(app).click();
  await expect(needsPanel(app)).toBeVisible();
  await pinsButton(app).click();
  await expect(pinsPanel(app)).toBeVisible();
  await expect(needsPanel(app)).toHaveCount(0);
  await needsButton(app).click();
  await expect(needsPanel(app)).toBeVisible();
  await expect(pinsPanel(app)).toHaveCount(0);

  await pinsButton(app).click();
  await app.keyboard.press('Escape');
  await expect(pinsPanel(app)).toHaveCount(0);

  await pinsButton(app).click();
  await main(app).click({ position: { x: 400, y: 300 } });
  await expect(pinsPanel(app)).toHaveCount(0);
});

test('a panel that hover opened goes when the pointer leaves it', async ({ app }) => {
  await pinsButton(app).hover();
  await expect(pinsPanel(app)).toBeVisible();
  await main(app).hover({ position: { x: 600, y: 400 } });
  await expect(pinsPanel(app)).toHaveCount(0);
});

test('the pinned panel works from the keyboard', async ({ app }) => {
  await pinsButton(app).focus();
  await app.keyboard.press('Enter');
  await expect(panelRow(app, 'Shaping')).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await expect(panelRow(app, 'Weekend in Lisbon')).toBeFocused();
  await app.keyboard.press('ArrowUp');
  await expect(panelRow(app, 'Shaping')).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(pinsPanel(app)).toHaveCount(0);
  await expect(pinsButton(app)).toBeFocused();

  await app.keyboard.press('Enter');
  await app.keyboard.press('Enter');
  await expect(pinsPanel(app)).toHaveCount(0);
  await expect(title(app)).toHaveText('Shaping');
});

test('a row of the panel has the menu of a session row, and the button goes with the last pin', async ({
  app,
}) => {
  // Opened by hover: using the menu must not close it.
  await pinsButton(app).hover();
  await panelRow(app, 'Shaping').click({ button: 'right' });
  await expect(app.getByRole('menu').getByRole('menuitem')).toHaveText([
    'Unpin',
    'Rename',
    'Archive',
  ]);
  // Esc closes the menu, and then the panel.
  await app.keyboard.press('Escape');
  await expect(app.getByRole('menu')).toHaveCount(0);
  await expect(pinsPanel(app)).toBeVisible();

  await panelRow(app, 'Shaping').click({ button: 'right' });
  await choose(app, 'Rename');
  await pinsPanel(app).getByRole('textbox', { name: 'Session title' }).fill('Shaping, part two');
  await app.keyboard.press('Enter');
  await expect(pinsPanel(app).locator('.srow .st')).toHaveText([
    'Shaping, part two',
    'Weekend in Lisbon',
  ]);

  await panelRow(app, 'part two').click({ button: 'right' });
  await choose(app, 'Unpin');
  await expect(pinsPanel(app).locator('.srow .st')).toHaveText(['Weekend in Lisbon']);
  await panelRow(app, 'Lisbon').click({ button: 'right' });
  await choose(app, 'Unpin');
  await expect(pinsButton(app)).toHaveCount(0);
  await expect(pinsPanel(app)).toHaveCount(0);

  // A new pin brings the button back, with its panel closed.
  const { row } = await orbitSession(app);
  await row.click({ button: 'right' });
  await choose(app, 'Pin to top');
  await expect(pinsButton(app)).toBeVisible();
  await expect(pinsPanel(app)).toHaveCount(0);
});

test('a focused row of the panel takes the keys of a session row', async ({ app }) => {
  await pinsButton(app).focus();
  await app.keyboard.press('Enter');
  await app.keyboard.press('e');
  await expect(pinsPanel(app).locator('.srow .st')).toHaveText(['Weekend in Lisbon']);
  await expect(panelRow(app, 'Lisbon')).toBeFocused();
  await app.keyboard.press('p');
  await expect(pinsButton(app)).toHaveCount(0);
});
