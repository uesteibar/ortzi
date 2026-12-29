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
  await expect(finder.locator('.f-h')).toHaveText(['Bot chats', 'Sessions']);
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
