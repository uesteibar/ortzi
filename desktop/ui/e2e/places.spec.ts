import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const picker = (app: Page) => app.getByRole('dialog', { name: 'New session: pick a place' });
const chip = (app: Page) => app.getByRole('button', { name: /^Starts in / });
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
  await expect(chip(app)).toHaveText('Orbit › Meridian');
  await expect(field(app)).toBeFocused();
});

test('the chip changes the place and the typed text comes along', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Orbit');
  await app.keyboard.press('Alt+n');
  await expect(chip(app)).toHaveText('Orbit');
  await app.keyboard.type('Ship the release notes');

  await chip(app).click();
  await picker(app).getByRole('combobox').fill('civic');
  await picker(app).getByRole('option', { name: 'Civic' }).click();

  await expect(chip(app)).toHaveText('Civic');
  await expect(field(app)).toHaveValue('Ship the release notes');
  await expect(field(app)).toBeFocused();

  // Esc closes the picker and keeps the draft.
  await chip(app).click();
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
  await expect(chip(app)).toHaveText('Civic');
  await expect(chip(app)).toBeFocused();
});
