// The draft of a new session is one sentence, and its two dark words choose the place.
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const main = (app: Page) => app.getByRole('main');
const title = (app: Page) => main(app).getByRole('heading', { level: 1 });
const field = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const sentence = (app: Page) => main(app).locator('.say');
const botWord = (app: Page) => sentence(app).getByRole('button').first();
const projectWord = (app: Page) => sentence(app).getByRole('button').nth(1);
const menu = (app: Page) => app.getByRole('menu');
const rows = (app: Page) => menu(app).getByRole('menuitemradio');
const names = (app: Page) => rows(app).locator('.mi-t');
const row = (app: Page, name: string) => rows(app).filter({ has: app.getByText(name, { exact: true }) });
const chosen = (app: Page) => menu(app).locator('[aria-checked="true"] .mi-t');

const says = (app: Page, bot: string, project: string) =>
  expect(sentence(app)).toHaveText(`Start a session with ${bot} in ${project}.`);

/** A draft of Orbit, in no project. */
async function draftOfOrbit(app: Page) {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
  await app.keyboard.press('Alt+n');
  await says(app, 'Orbit', 'no project');
}

async function under(open: Locator, word: Locator) {
  const [list, at] = [(await open.boundingBox())!, (await word.boundingBox())!];
  expect(Math.abs(list.x - at.x)).toBeLessThanOrEqual(2);
  expect(list.y).toBeGreaterThanOrEqual(at.y + at.height);
}

test('each word opens its menu under itself, with the chosen row marked', async ({ app }) => {
  await draftOfOrbit(app);
  await expect(main(app).getByText('The session starts with your first message.')).toBeVisible();

  await botWord(app).click();
  await under(menu(app), botWord(app));
  await expect(botWord(app)).toHaveAttribute('aria-expanded', 'true');
  await expect(names(app)).toHaveText([
    'Orbit',
    'Sentinel',
    'Juno',
    'Civic',
    'Ledger',
    'Mirren',
    'Vesta',
    'Tinker',
  ]);
  await expect(chosen(app)).toHaveText('Orbit');
  // A second press on the word closes it.
  await botWord(app).click();
  await expect(menu(app)).toBeHidden();

  await projectWord(app).click();
  await under(menu(app), projectWord(app));
  // Every project of the bot, also the empty one, and "No project" last.
  await expect(names(app)).toHaveText(['Meridian', 'Atlas', 'Ortzi', 'Harbor', 'No project']);
  await expect(chosen(app)).toHaveText('No project');
  await row(app, 'Atlas').click();
  await expect(menu(app)).toBeHidden();
  await says(app, 'Orbit', 'Atlas');
  await expect(field(app)).toBeFocused();
});

test('the words work by key, and Esc closes the menu before it leaves the draft', async ({ app }) => {
  await draftOfOrbit(app);
  await app.getByRole('button', { name: 'Hide the sessions of Orbit' }).focus();
  await app.keyboard.press('Tab');
  await expect(botWord(app)).toBeFocused();
  await app.keyboard.press('Tab');
  await expect(projectWord(app)).toBeFocused();

  await app.keyboard.press('Enter');
  await under(menu(app), projectWord(app));
  await expect(row(app, 'No project')).toBeFocused();
  // Down from the last row is the first one.
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('ArrowDown');
  await expect(row(app, 'Atlas')).toBeFocused();
  await app.keyboard.press('Enter');
  await says(app, 'Orbit', 'Atlas');

  await botWord(app).focus();
  await app.keyboard.press('Space');
  await expect(row(app, 'Orbit')).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(menu(app)).toBeHidden();
  await expect(botWord(app)).toBeFocused();
  await says(app, 'Orbit', 'Atlas');

  // With no menu open, a letter is for the message.
  await app.keyboard.press('a');
  await expect(field(app)).toBeFocused();
  await expect(field(app)).toHaveValue('a');
  await field(app).fill('');
  await projectWord(app).focus();
  await app.keyboard.press('Escape');
  await expect(title(app)).toHaveText('Orbit');
});

test('text and files come along to the chosen place, where the session starts', async ({ app }) => {
  await draftOfOrbit(app);
  await app.keyboard.type('Sort the receipts');
  await main(app)
    .locator('input[type="file"]')
    .setInputFiles({ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('notes') });
  const attached = main(app).getByRole('list', { name: 'Attached files' });

  await projectWord(app).click();
  await row(app, 'Meridian').click();
  await says(app, 'Orbit', 'Meridian');

  // Juno has no project of that name.
  await botWord(app).click();
  await row(app, 'Juno').click();
  await says(app, 'Juno', 'no project');
  await expect(field(app)).toHaveValue('Sort the receipts');
  await expect(attached).toContainText('notes.txt');

  await projectWord(app).click();
  await expect(names(app)).toHaveText(['Home', 'Paperwork', 'Garden', 'Recipes', 'No project']);
  await row(app, 'Paperwork').click();
  await says(app, 'Juno', 'Paperwork');
  await expect(field(app)).toHaveValue('Sort the receipts');
  await expect(attached).toContainText('notes.txt');

  await field(app).press('Enter');
  await expect(title(app)).toHaveText('Sort the receipts');
  const paperwork = app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('region', { name: 'Paperwork' });
  await expect(paperwork.locator('.srow[aria-current="page"]')).toContainText('Sort the receipts');
});
