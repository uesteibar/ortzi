import type { Page } from '@playwright/test';
import { expect, test } from './harness';

const picker = (app: Page) => app.getByRole('dialog', { name: 'New session: pick a place' });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });

test('the picker shows recent places first and a query filters them', async ({ app }) => {
  await app.getByRole('button', { name: 'New session in a place you pick' }).click();
  const input = picker(app).getByRole('combobox', { name: 'New session in…' });
  await expect(input).toBeFocused();
  await expect(picker(app).locator('.f-h')).toHaveText(['Recent', 'All places']);
  const all = await picker(app).getByRole('option').count();
  expect(all).toBeGreaterThan(3);

  await input.fill('meridian');
  await expect(picker(app).locator('.f-h')).toHaveCount(0);
  await expect(picker(app).getByRole('option')).toHaveText(['Orbit › Meridian']);

  await input.press('Enter');
  await expect(picker(app)).toBeHidden();
  await expect(app.getByRole('main').locator('.say')).toHaveText(
    'Start a session with Orbit in Meridian.',
  );
  await expect(field(app)).toBeFocused();
});
