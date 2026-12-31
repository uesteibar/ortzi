// The approval chip and its popover. On the fixture Orbit is set to Smart and Ledger to Off.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const chip = (app: Page) => app.getByTitle('Approvals', { exact: true });
const popover = (app: Page) => app.getByRole('dialog', { name: /^Approvals/ });
const rows = (app: Page) => popover(app).getByRole('menuitemradio');
const row = (app: Page, name: string) =>
  rows(app).filter({ has: app.getByText(name, { exact: true }) });
const inUse = (app: Page) => popover(app).getByRole('menuitemradio', { checked: true });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const title = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });

async function session(app: Page, bot: string, name: string) {
  await botRow(app, bot).click();
  await sessions(app).locator('.srow[data-session]', { hasText: name }).click();
  await expect(title(app)).toContainText(name);
}

async function botChat(app: Page, bot: string) {
  await botRow(app, bot).click();
  await expect(title(app)).toHaveText(bot);
}

async function take(app: Page, name: string) {
  await chip(app).click();
  await row(app, name).click();
  await expect(popover(app)).toHaveCount(0);
  await expect(field(app)).toBeFocused();
}

test('a session asks as its bot is set, or runs without asking', async ({ app }) => {
  await session(app, 'Orbit', 'MER-366');
  await expect(chip(app)).toHaveText('Ask');

  await chip(app).click();
  await expect(popover(app)).toHaveAccessibleName('Approvals · this chat');
  await expect(rows(app)).toHaveText([
    'AskAs Orbit is set: Smart',
    'OffRun without asking, in this chat only',
  ]);
  await expect(inUse(app)).toContainText('Ask');
  await expect(inUse(app)).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');
  await expect(chip(app)).toHaveText('Off');
  await expect(field(app)).toBeFocused();
});

test('the bot chat sets the mode that the sessions of the bot ask by', async ({ app }) => {
  await botChat(app, 'Orbit');
  await expect(chip(app)).toHaveText('Smart');

  await chip(app).click();
  await expect(popover(app)).toHaveAccessibleName('Approvals · every chat of Orbit');
  await expect(rows(app)).toHaveText([
    'ManualAsk before every risky action',
    'SmartJudge each action, ask when in doubt',
    'OffRun without asking',
  ]);
  await row(app, 'Manual').click();
  await expect(chip(app)).toHaveText('Manual');

  await session(app, 'Orbit', 'MER-366');
  await chip(app).click();
  await expect(row(app, 'Ask')).toContainText('As Orbit is set: Manual');
});

test('a session of a bot that is Off is Off, and says where to change that', async ({ app }) => {
  await session(app, 'Ledger', 'Q4 summary');
  await expect(chip(app)).toHaveText('Off');

  await chip(app).click();
  await expect(row(app, 'Ask')).toBeDisabled();
  await expect(row(app, 'Ask')).toContainText('Ledger is set to Off. Change it in its bot chat.');
  await expect(inUse(app)).toContainText('Off');
  await expect(inUse(app)).toBeFocused();
});

test('a new session starts on Ask, and keeps what was chosen for it', async ({ app }) => {
  await session(app, 'Orbit', 'MER-366');
  await app.keyboard.press('Control+n');
  await expect(chip(app)).toHaveText('Ask');

  await take(app, 'Off');
  await expect(chip(app)).toHaveText('Off');
  // The choice stays with the draft while he looks elsewhere.
  await botChat(app, 'Orbit');
  await expect(chip(app)).toHaveText('Smart');
  await session(app, 'Orbit', 'MER-366');
  await app.keyboard.press('Control+n');
  await expect(chip(app)).toHaveText('Off');

  await field(app).fill('Run the checks.');
  await app.keyboard.press('Enter');
  await expect(title(app)).toContainText('Run the checks');
  await expect(chip(app)).toHaveText('Off');
});

test('⇧⌘A opens and closes the approvals, and the sheet and the finder have it', async ({
  app,
}) => {
  await session(app, 'Orbit', 'MER-366');
  await expect(chip(app)).toBeVisible();

  await app.keyboard.press('Control+Shift+A');
  await expect(popover(app)).toBeVisible();
  await app.keyboard.press('Control+Shift+A');
  await expect(popover(app)).toHaveCount(0);

  await app.keyboard.press('Control+/');
  const sheet = app.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet.locator('.help-r', { hasText: 'Change the approvals' })).toContainText('A');
  await app.keyboard.press('Escape');

  await app.keyboard.press('Control+k');
  await app.keyboard.type('change the approvals');
  const finder = app.getByRole('dialog', { name: 'Search' });
  await expect(finder.getByRole('option').first()).toContainText('Change the approvals');
  await app.keyboard.press('Enter');
  await expect(popover(app)).toBeVisible();
  await app.keyboard.press('Tab');
  await expect(popover(app)).toHaveCount(0);
  await expect(field(app)).toBeFocused();
});
