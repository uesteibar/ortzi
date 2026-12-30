import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const heading = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });

test('⌘ and a number, or Ctrl and a number, open the bot chats in order', async ({ app }) => {
  for (const [keys, name] of [
    ['Meta+2', 'Sentinel'],
    ['Control+4', 'Civic'],
    ['Control+1', 'Orbit'],
  ] as const) {
    await app.keyboard.press(keys);
    await expect(heading(app)).toHaveText(name);
  }
});

test('arrows move in a list and between the columns, and Enter opens', async ({ app }) => {
  await botRow(app, 'Sentinel').focus();
  await app.keyboard.press('ArrowUp');
  await expect(botRow(app, 'Orbit')).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(heading(app)).toHaveText('Orbit');

  await app.keyboard.press('ArrowRight');
  const botChat = sessions(app).getByRole('button', { name: /Bot chat/ });
  await expect(botChat).toBeFocused();
  await app.keyboard.press('ArrowDown');
  const header = sessions(app).getByRole('button', { name: /^Meridian/ });
  await expect(header).toBeFocused();

  await app.keyboard.press('ArrowLeft');
  await expect(header).toHaveAttribute('aria-expanded', 'false');
  await app.keyboard.press('ArrowRight');
  await expect(header).toHaveAttribute('aria-expanded', 'true');

  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('ArrowLeft');
  await expect(botRow(app, 'Orbit')).toBeFocused();
});

test('arrow down from the filter goes to the first session', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const filter = sessions(app).getByRole('textbox', { name: 'Filter sessions' });
  await filter.focus();
  await app.keyboard.press('ArrowDown');
  await expect(sessions(app).getByRole('button', { name: /MER-377/ })).toBeFocused();
});

test('in a new session, typing with nothing focused writes in the composer', async ({ app }) => {
  await botRow(app, 'Civic').click();
  await expect(heading(app)).toHaveText('Civic');
  await app.keyboard.press('Alt+n');
  await expect(field(app)).toBeFocused();
  await field(app).blur();
  await app.keyboard.type('hello');
  await expect(field(app)).toHaveValue('hello');
  await expect(field(app)).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(field(app)).not.toBeFocused();
});
