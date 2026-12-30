// Renaming a session: a right click on its row, or on its title over the chat.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const OLD = 'Protocol audit';

const main = (app: Page) => app.getByRole('main');
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const row = (app: Page, name: string) => sessions(app).locator('.srow', { hasText: name });
const heading = (app: Page) => main(app).getByRole('heading', { level: 1 });
const field = (app: Page) => app.getByRole('textbox', { name: 'Session title' });
const menu = (app: Page) => app.getByRole('menu');
const item = (app: Page, name: string) => menu(app).getByRole('menuitem', { name });
const toast = (app: Page) => app.locator('.toast');

/** The session is on screen, and its field is open from the menu of its row. */
async function renameRow(app: Page) {
  await botRow(app, 'Orbit').click();
  await row(app, OLD).click();
  await expect(heading(app)).toHaveText(OLD);
  await row(app, OLD).click({ button: 'right' });
  await item(app, 'Rename').click();
  await expect(field(app)).toBeFocused();
}

test('a right click on a row renames it in place, and Enter saves', async ({ app }) => {
  await renameRow(app);
  await expect(menu(app)).toHaveCount(0);
  // The whole title is selected: what he types takes its place.
  await expect(field(app)).toHaveValue(OLD);
  await app.keyboard.type('Wire check');
  await expect(field(app)).toHaveValue('Wire check');
  await app.keyboard.press('Enter');

  await expect(field(app)).toHaveCount(0);
  await expect(row(app, 'Wire check')).toBeFocused();
  await expect(row(app, OLD)).toHaveCount(0);
  await expect(heading(app)).toHaveText('Wire check');
});

test('Esc keeps the old title, and leaving the field saves', async ({ app }) => {
  await renameRow(app);
  await app.keyboard.type('Never mind');
  await app.keyboard.press('Escape');
  await expect(field(app)).toHaveCount(0);
  await expect(row(app, OLD)).toBeFocused();
  await expect(heading(app)).toHaveText(OLD);

  await row(app, OLD).click({ button: 'right' });
  await item(app, 'Rename').click();
  await app.keyboard.type('Left the field');
  await main(app).getByRole('textbox', { name: 'Message' }).click();
  await expect(row(app, 'Left the field')).toBeVisible();
  await expect(main(app).getByRole('textbox', { name: 'Message' })).toBeFocused();
});

test('a refused rename says why, and the old title stays', async ({ app }) => {
  await renameRow(app);
  await app.keyboard.press('Delete');
  await app.keyboard.press('Enter');
  await expect(toast(app)).toHaveText('A session needs a name');
  await expect(row(app, OLD)).toBeVisible();
  await expect(heading(app)).toHaveText(OLD);
});

test('a right click on the title over the chat renames the session', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await row(app, OLD).click();
  await heading(app).click({ button: 'right' });
  await expect(menu(app).getByRole('menuitem')).toHaveText(['Pin to top', 'Rename']);
  await item(app, 'Rename').click();
  await expect(field(app)).toBeFocused();
  await app.keyboard.type('From the top');
  await app.keyboard.press('Enter');
  await expect(heading(app)).toHaveText('From the top');
  await expect(row(app, 'From the top')).toBeVisible();
});

test('going elsewhere with the keyboard saves what he typed', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await row(app, OLD).click();
  await heading(app).click({ button: 'right' });
  await item(app, 'Rename').click();
  await app.keyboard.type('Kept anyway');
  await app.keyboard.press('Control+3');
  await expect(heading(app)).toHaveText('Juno');
  await botRow(app, 'Orbit').click();
  await expect(row(app, 'Kept anyway')).toBeVisible();
});

test('the menu of a row also archives, and Esc closes it', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect(heading(app)).toHaveText('Orbit');
  // One that is not at work, so it can be archived.
  const name = await sessions(app).locator('.srw.can .st').first().innerText();
  await row(app, name).click({ button: 'right' });
  await expect(menu(app).getByRole('menuitem')).toHaveText(['Pin to top', 'Rename', 'Archive']);
  await expect(item(app, 'Pin to top')).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await expect(item(app, 'Rename')).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await expect(item(app, 'Archive')).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(menu(app)).toHaveCount(0);
  await expect(row(app, name)).toBeFocused();

  await row(app, name).click({ button: 'right' });
  await item(app, 'Archive').click();
  await expect(row(app, name)).toHaveCount(0);
  await expect(toast(app)).toContainText('Archived');
});

test('a bot chat cannot be renamed, so it is not offered', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect(heading(app)).toHaveText('Orbit');
  await sessions(app).locator('.bcrow').click({ button: 'right' });
  await expect(menu(app)).toHaveCount(0);
  await heading(app).click({ button: 'right' });
  await expect(menu(app)).toHaveCount(0);
});

test('a field left untouched is gone when he comes back', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await row(app, OLD).click();
  await heading(app).click({ button: 'right' });
  await item(app, 'Rename').click();
  await app.keyboard.press('Control+3');
  await expect(heading(app)).toHaveText('Juno');
  await botRow(app, 'Orbit').click();
  await row(app, OLD).click();
  await expect(heading(app)).toHaveText(OLD);
  await expect(field(app)).toHaveCount(0);
});
