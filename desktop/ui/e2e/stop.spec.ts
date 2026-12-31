// Esc stops the running turn, after whatever else takes Esc.
import type { Page } from '@playwright/test';
import { expect, test } from './harness';

/** The composer's one drop-down: model, effort and approvals. */
const dropDown = (app: Page) =>
  app.getByRole('dialog', { name: 'Model, effort and approvals', exact: true });

const RUNNING = 'MER-378';
const REST_MS = 300;

const main = (app: Page) => app.getByRole('main');
const heading = (app: Page) => main(app).getByRole('heading', { level: 1 });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const row = (app: Page) => sessions(app).locator('.srow[data-session]', { hasText: RUNNING });
const rest = (app: Page) =>
  app.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());

async function openRunning(app: Page) {
  await row(app).click();
  await expect(heading(app)).toContainText(RUNNING);
  await running(app);
}

/** The turn still runs, also a moment after the key: a stop takes a round to show. */
async function running(app: Page) {
  await app.waitForTimeout(REST_MS);
  await expect(field(app)).toHaveAttribute('placeholder', 'Steer Orbit while it works');
}

const stopped = (app: Page) =>
  expect(field(app)).toHaveAttribute('placeholder', 'Message Orbit');

test('Esc in the composer stops the turn at once, and the focus and the text stay', async ({
  app,
}) => {
  await openRunning(app);
  await field(app).fill('half a thought');
  await app.keyboard.press('Escape');
  await stopped(app);
  await expect(field(app)).toBeFocused();
  await expect(field(app)).toHaveValue('half a thought');
});

test('Esc stops from a focused row', async ({ app }) => {
  await openRunning(app);
  await row(app).focus();
  await app.keyboard.press('Escape');
  await stopped(app);
});

test('Esc stops with nothing focused', async ({ app }) => {
  await openRunning(app);
  await rest(app);
  await app.keyboard.press('Escape');
  await stopped(app);
});

test('⌘. no longer stops: it shows and hides the sessions', async ({ app }) => {
  await openRunning(app);
  await app.keyboard.press('Control+.');
  await expect(app.getByRole('navigation', { name: 'Breadcrumb' })).toBeVisible();
  await running(app);
  await app.keyboard.press('Meta+.');
  await expect(app.getByRole('navigation', { name: 'Breadcrumb' })).toHaveCount(0);
  await app.keyboard.press('Control+\\');
  await expect(app.getByRole('navigation', { name: 'Breadcrumb' })).toHaveCount(0);
});

const LAYERS: [string, (app: Page) => Promise<unknown>, (app: Page) => Promise<unknown>][] = [
  [
    'the finder',
    (app) => app.keyboard.press('Control+k'),
    (app) => expect(app.getByRole('dialog', { name: 'Search' })).toHaveCount(0),
  ],
  [
    'the help sheet',
    (app) => app.keyboard.press('Control+/'),
    (app) => expect(app.getByRole('dialog', { name: 'Keyboard shortcuts' })).toHaveCount(0),
  ],
  [
    'a menu',
    (app) => heading(app).click({ button: 'right' }),
    (app) => expect(app.getByRole('menu')).toHaveCount(0),
  ],
  [
    'the composer’s drop-down',
    async (app) => {
      await app.keyboard.press('Control+Shift+M');
      await expect(dropDown(app)).toBeVisible();
    },
    (app) => expect(dropDown(app)).toHaveCount(0),
  ],
  [
    'the running tasks',
    async (app) => {
      await main(app).locator('header').getByRole('button', { name: /tasks? running$/ }).click();
      await expect(app.getByRole('list', { name: 'Running tasks' })).toBeVisible();
    },
    (app) => expect(app.getByRole('list', { name: 'Running tasks' })).toHaveCount(0),
  ],
  [
    'the drop-down on the approvals',
    async (app) => {
      await app.keyboard.press('Control+Shift+A');
      await expect(dropDown(app)).toBeVisible();
    },
    (app) => expect(dropDown(app)).toHaveCount(0),
  ],
  [
    'a title being renamed',
    async (app) => {
      await rest(app);
      await app.keyboard.press('r');
      await expect(app.getByRole('textbox', { name: 'Session title' })).toBeFocused();
    },
    (app) => expect(app.getByRole('textbox', { name: 'Session title' })).toHaveCount(0),
  ],
  [
    'a filter with text in it',
    (app) => sessions(app).getByRole('textbox', { name: 'Filter sessions' }).fill('MER'),
    (app) => expect(sessions(app).getByRole('textbox', { name: 'Filter sessions' })).toHaveValue(''),
  ],
  [
    'an edit of a queued message',
    (app) => app.getByRole('button', { name: 'Edit the queued message' }).click(),
    (app) => expect(field(app)).toHaveValue(''),
  ],
];

for (const [name, open, closed] of LAYERS) {
  test(`Esc closes ${name} first, and the next press stops`, async ({ app }) => {
    await openRunning(app);
    await open(app);
    await app.keyboard.press('Escape');
    await closed(app);
    await running(app);
    await app.keyboard.press('Escape');
    await stopped(app);
  });
}

test('a held Esc closes the layer and stops nothing', async ({ app }) => {
  await openRunning(app);
  await app.keyboard.press('Control+k');
  await app.keyboard.down('Escape');
  await app.keyboard.down('Escape');
  await app.keyboard.down('Escape');
  await app.keyboard.up('Escape');
  await running(app);
});

test('a held Esc stops once and leaves the composer its focus', async ({ app }) => {
  await openRunning(app);
  await field(app).focus();
  await app.keyboard.down('Escape');
  await stopped(app);
  await app.keyboard.down('Escape');
  await app.keyboard.up('Escape');
  await expect(field(app)).toBeFocused();
});

test('the Esc of an input method stops nothing', async ({ app }) => {
  await openRunning(app);
  await field(app).focus();
  for (const composing of [{ isComposing: true }, { keyCode: 229 }]) {
    await field(app).dispatchEvent('keydown', { key: 'Escape', bubbles: true, ...composing });
  }
  await running(app);
  await expect(field(app)).toBeFocused();
});

test('the sheet, the finder and the Stop button say Esc', async ({ app }) => {
  await openRunning(app);
  await expect(main(app).getByRole('button', { name: 'Stop', exact: true })).toHaveAttribute(
    'title',
    'Stop (Esc)',
  );
  await app.keyboard.press('Control+/');
  const sheet = app.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet.locator('.hrow, li, tr, div').filter({ hasText: /^Stop the turnEsc$/ }).first())
    .toBeVisible();
  await app.keyboard.press('Escape');
  await app.keyboard.press('Control+k');
  await app.keyboard.type('stop the turn');
  const command = app.getByRole('option', { name: /Stop the turn/ });
  await expect(command).toContainText('Esc');
  await command.click();
  await stopped(app);
});
