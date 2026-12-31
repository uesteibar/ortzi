import { botRow, expect, test } from './harness';

test('the panel lists what waits, longest first, and each row opens its bot', async ({ app }) => {
  const button = app.getByRole('button', { name: 'Needs you: 2' });
  await button.click();
  const panel = app.getByRole('dialog', { name: 'Needs you' });
  const rows = panel.getByRole('button');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText('Which slot do I book for the car inspection?');
  await expect(rows.nth(1)).toContainText('Orbit wants to run a command');

  await rows.nth(0).click();
  await expect(panel).toBeHidden();
  await expect(botRow(app, 'Juno')).toHaveAttribute('aria-current', 'page');

  await button.click();
  await rows.nth(1).click();
  await expect(botRow(app, 'Orbit')).toHaveAttribute('aria-current', 'page');
});

test('the list of bots has the same button and panel, with the words', async ({ app }) => {
  await app.keyboard.press('Meta+b');
  const button = app.getByRole('button', { name: 'Needs you: 2' });
  await expect(button).toContainText('Needs you');
  await button.click();
  const panel = app.getByRole('dialog', { name: 'Needs you' });
  await panel.getByRole('button', { name: /Orbit wants to run a command/ }).click();
  await expect(panel).toBeHidden();
  await expect(app.getByRole('main')).toContainText('Orbit wants to run a command');
});

test('the panel opens with the keyboard and Esc gives the focus back', async ({ app }) => {
  const button = app.getByRole('button', { name: 'Needs you: 2' });
  await button.focus();
  await app.keyboard.press('Enter');
  const panel = app.getByRole('dialog', { name: 'Needs you' });
  await expect(panel.getByRole('button').first()).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await expect(button).toBeFocused();
});
