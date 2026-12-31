// The approvals in the composer's drop-down. On the fixture Orbit is set to Smart and Ledger to Off.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const CONTROLS = 'Model, effort and approvals';
const chip = (app: Page) => app.getByTitle(CONTROLS, { exact: true });
/** The chip marks approvals that are Off, and no other choice. */
const shield = (app: Page) => chip(app).locator('.lucide-shield-off');
const picker = (app: Page) => app.getByRole('dialog', { name: CONTROLS, exact: true });
const part = (app: Page) => picker(app).getByRole('radiogroup', { name: /^Approvals/ });
const choices = (app: Page) => part(app).getByRole('radio');
const choice = (app: Page, name: string) => part(app).getByRole('radio', { name, exact: true });
const inUse = (app: Page) => part(app).getByRole('radio', { checked: true });
/** The line under the choices: what the one in use means, or why one cannot be taken. */
const line = (app: Page) => picker(app).locator('.pm-why');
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

async function close(app: Page) {
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
}

/** Opens the drop-down with the mouse and takes a choice. The drop-down stays open. */
async function take(app: Page, name: string) {
  await chip(app).click();
  await choice(app, name).click();
  await expect(inUse(app)).toHaveText(name);
}

test('a session asks as its bot is set, or runs without asking', async ({ app }) => {
  await session(app, 'Orbit', 'MER-366');
  await chip(app).click();

  await expect(part(app)).toHaveAccessibleName('Approvals · this chat');
  await expect(choices(app)).toHaveText(['Ask', 'Off']);
  await expect(inUse(app)).toHaveText('Ask');
  await expect(line(app)).toHaveText('As Orbit is set: Smart');
  await expect(shield(app)).toHaveCount(0);

  await choice(app, 'Off').click();
  await expect(inUse(app)).toHaveText('Off');
  await expect(line(app)).toHaveText('Run without asking, in this chat only');
  await expect(shield(app)).toBeVisible();
  await close(app);
  await expect(field(app)).toBeFocused();
});

test('the bot chat sets the mode that the sessions of the bot ask by', async ({ app }) => {
  await botChat(app, 'Orbit');
  await chip(app).click();

  await expect(part(app)).toHaveAccessibleName('Approvals · every chat of Orbit');
  await expect(choices(app)).toHaveText(['Manual', 'Smart', 'Off']);
  await expect(inUse(app)).toHaveText('Smart');
  await expect(line(app)).toHaveText('Judge each action, ask when in doubt');
  await choice(app, 'Manual').click();
  await expect(inUse(app)).toHaveText('Manual');
  await expect(line(app)).toHaveText('Ask before every risky action');
  await close(app);

  await session(app, 'Orbit', 'MER-366');
  await chip(app).click();
  await expect(line(app)).toHaveText('As Orbit is set: Manual');
});

test('a session of a bot that is Off is Off, and says where to change that', async ({ app }) => {
  await session(app, 'Ledger', 'Q4 summary');
  await expect(shield(app)).toBeVisible();
  await expect(chip(app)).toHaveAccessibleName(/approvals Off$/);

  await app.keyboard.press('Control+Shift+A');
  await expect(inUse(app)).toHaveText('Off');
  await expect(inUse(app)).toBeFocused();
  await expect(choice(app, 'Ask')).toBeDisabled();
  await expect(line(app)).toHaveText('Ledger is set to Off. Change it in its bot chat.');
  // The keys do not stop on a choice that cannot be taken.
  await app.keyboard.press('ArrowLeft');
  await expect(inUse(app)).toBeFocused();
});

test('a new session starts on Ask, and keeps what was chosen for it', async ({ app }) => {
  await session(app, 'Orbit', 'MER-366');
  await app.keyboard.press('Control+n');
  await chip(app).click();
  await expect(inUse(app)).toHaveText('Ask');
  await close(app);

  await take(app, 'Off');
  await close(app);
  await expect(shield(app)).toBeVisible();
  // The choice stays with the draft while he looks elsewhere.
  await botChat(app, 'Orbit');
  await expect(shield(app)).toHaveCount(0);
  await session(app, 'Orbit', 'MER-366');
  await app.keyboard.press('Control+n');
  await expect(shield(app)).toBeVisible();

  await field(app).fill('Run the checks.');
  await app.keyboard.press('Enter');
  await expect(title(app)).toContainText('Run the checks');
  await expect(shield(app)).toBeVisible();
});

test('⇧⌘A opens on the choice in use and closes, and the sheet and the finder have it', async ({
  app,
}) => {
  await session(app, 'Orbit', 'MER-366');
  await expect(chip(app)).toHaveAccessibleName(/approvals Ask$/);

  await app.keyboard.press('Control+Shift+A');
  await expect(inUse(app)).toBeFocused();
  await app.keyboard.press('ArrowRight');
  await app.keyboard.press('Enter');
  await expect(inUse(app)).toHaveText('Off');
  await app.keyboard.press('Control+Shift+A');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();

  await app.keyboard.press('Control+/');
  const sheet = app.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet.locator('.help-r', { hasText: 'Change the approvals' })).toContainText('A');
  await app.keyboard.press('Escape');

  await app.keyboard.press('Control+k');
  await app.keyboard.type('change the approvals');
  const finder = app.getByRole('dialog', { name: 'Search' });
  await expect(finder.getByRole('option').first()).toContainText('Change the approvals');
  await app.keyboard.press('Enter');
  await expect(inUse(app)).toBeFocused();
});
