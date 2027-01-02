import { expect, test } from './harness';

test('Ctrl+K opens the finder, typing filters, ↓ and ↵ open the second row, Esc closes', async ({
  app,
}) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const field = finder.getByRole('combobox', { name: 'Search bot chats and sessions' });
  const rows = finder.getByRole('option');
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Orbit');

  await app.keyboard.press('Control+k');
  await expect(field).toBeFocused();
  await expect(finder.locator('.f-h')).toHaveText(['Recent', 'Bot chats', 'Commands', 'More']);
  await expect(rows.first()).toHaveAttribute('aria-selected', 'true');
  const all = await rows.count();

  await app.keyboard.type('MER-37');
  await expect(finder.locator('.f-h')).toHaveText(['Sessions']);
  expect(await rows.count()).toBeLessThan(all);
  const second = await rows.nth(1).locator('.f-t').innerText();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');

  await expect(finder).toBeHidden();
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText(second);
  await expect(app.getByRole('textbox', { name: 'Message' })).toBeFocused();

  await app.getByRole('button', { name: 'Search', exact: true }).click();
  await expect(field).toHaveValue('');
  await app.keyboard.press('Escape');
  await expect(finder).toBeHidden();
});

test('with nothing typed, the five chats active last are first, each shown once', async ({
  app,
}) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const rows = finder.getByRole('option');
  await app.keyboard.press('Control+k');

  await expect(finder.locator('.f-h')).toHaveText(['Recent', 'Bot chats', 'Commands', 'More']);
  // "Recent" is the first five rows: sessions and bot chats, the latest first, of more than one bot.
  const titles = [
    'MER-378 · Saved views: server',
    'Protocol audit',
    'Sentinel',
    'MER-377 · Workspace switch opens the last page',
    'Juno',
  ];
  for (const [at, title] of titles.entries()) {
    await expect(rows.nth(at).locator('.f-t')).toHaveText(title);
  }
  // A bot chat up there is not under "Bot chats" too.
  await expect(rows.nth(5).locator('.f-t')).toHaveText('Orbit');
  for (const name of ['Sentinel', 'Juno']) {
    await expect(rows.filter({ has: app.locator('.f-t', { hasText: name }) })).toHaveCount(1);
  }

  await expect(rows.first()).toHaveAttribute('aria-selected', 'true');
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText(titles[1]!);
});

test('of an old and a new session that match, the new one is first', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  await app.keyboard.press('Control+k');
  // The word stands earlier in the old title, which would put it first on the match alone.
  await app.keyboard.type('page');

  const titles = finder.getByRole('option').locator('.f-t');
  await expect(titles.filter({ hasText: 'Search reaches every page' }).first()).toBeVisible();
  const shown = await titles.allInnerTexts();
  const newer = shown.findIndex((t) => t.startsWith('MER-377'));
  const older = shown.findIndex((t) => t.endsWith('Search reaches every page'));
  expect(newer).toBeGreaterThanOrEqual(0);
  expect(newer).toBeLessThan(older);
});

test('a query that matches a place offers a new session there', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  await app.keyboard.press('Control+k');
  await app.keyboard.type('meridian');
  await expect(finder.getByRole('option', { name: 'New session in Orbit › Meridian' })).toBeVisible();

  await app.keyboard.press('Control+a');
  await app.keyboard.type('qqq');
  await expect(finder.getByText('Nothing matches “qqq”.')).toBeVisible();
});

test('opening a session opens its collapsed project', async ({ app }) => {
  await app.getByRole('navigation', { name: 'Bots' }).getByRole('button', { name: /^Orbit\./ }).click();
  const sessions = app.getByRole('complementary', { name: 'Sessions' });
  const header = sessions.getByRole('region', { name: 'Meridian' }).locator('.gh');
  await header.click();
  await expect(header).toHaveAttribute('aria-expanded', 'false');

  await app.keyboard.press('Control+k');
  await app.keyboard.type('MER-377');
  await app.keyboard.press('Enter');

  await expect(header).toHaveAttribute('aria-expanded', 'true');
  await expect(sessions.getByRole('button', { name: /MER-377/ })).toBeVisible();
});

test('commands come first, ranked by the core, with their keys', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const rows = finder.getByRole('option');
  const row = app.locator('.srow[data-session]', { hasText: 'MER-366' });
  await row.focus();
  await app.keyboard.press('Control+k');
  // With nothing typed, only the sheet is offered, the last command before "More".
  await expect(finder.locator('.f-h')).toHaveText(['Recent', 'Bot chats', 'Commands', 'More']);
  await expect(finder.locator('.f-h:text("Commands") + [role=option]')).toContainText(
    'Keyboard shortcuts',
  );

  // A chain of word starts.
  await app.keyboard.type('kesh');
  await expect(finder.locator('.f-h').first()).toHaveText('Commands');
  await expect(rows.first()).toContainText('Keyboard shortcuts');
  await expect(rows.first().locator('kbd')).toHaveText(['?', 'Ctrl', '/']);
  await app.keyboard.press('Enter');

  // It runs for where he was before the finder.
  const sheet = app.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet.getByRole('heading', { level: 3 }).first()).toHaveText(
    'Lists: bots and sessions · where you are',
  );
  await app.keyboard.press('Escape');
  await expect(row).toBeFocused();
});

test('a command of the open chat is offered and runs, ⌃N and ⌃P move', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const rows = finder.getByRole('option');
  await app.keyboard.press('Control+k');
  await app.keyboard.type('deny');
  await expect(finder.getByRole('option', { name: /^Deny/ })).toHaveCount(0);

  await app.keyboard.press('Escape');
  await app.keyboard.press('Control+j');
  await app.keyboard.press('Control+j');
  const card = app.getByRole('group', { name: 'Approval waiting for you' });
  await expect(card).toBeVisible();
  await app.keyboard.press('Control+k');
  await expect(rows.first()).toBeVisible();
  await app.keyboard.press('Control+n');
  await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
  await app.keyboard.press('Control+p');
  await expect(rows.first()).toHaveAttribute('aria-selected', 'true');

  await app.keyboard.type('deny');
  await expect(rows.first()).toContainText('Deny');
  await app.keyboard.press('Enter');
  await expect(card).toBeHidden();
  await expect(app.getByRole('main').locator('.row.receipt').last()).toContainText('Denied');
});
