import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const meridian = (app: Page) => sessions(app).getByRole('region', { name: 'Meridian' });
const toast = (app: Page) => app.locator('.toast');
const title = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });

/** Orbit on screen, and the first row of Meridian that can be archived. */
async function setUp(app: Page) {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
  const wrapper = meridian(app).locator('.srw.can').first();
  const name = await wrapper.locator('.st').innerText();
  const count = Number(await meridian(app).locator('.gcount').innerText());
  return {
    name,
    count,
    row: meridian(app).locator('.srow', { hasText: name }),
    button: meridian(app).getByRole('button', { name: `Archive ${name}` }),
    counted: meridian(app).locator('.gcount'),
  };
}

test('hover shows Archive, and Undo puts the row back', async ({ app }) => {
  const { name, count, row, button, counted } = await setUp(app);
  await expect(button).toBeHidden();
  await row.hover();
  await expect(button).toBeVisible();
  await expect(row.locator('.sat')).toBeHidden();
  await button.click();

  await expect(row).toHaveCount(0);
  await expect(counted).toHaveText(String(count - 1));
  await expect(toast(app)).toContainText('Archived');
  await expect(toast(app)).toContainText(name);

  await toast(app).getByRole('button', { name: 'Undo' }).click();
  await expect(row).toBeVisible();
  await expect(counted).toHaveText(String(count));
  await expect(toast(app)).toHaveCount(0);
});

test('E archives the focused row and Ctrl+Z restores it', async ({ app }) => {
  const { count, row, counted } = await setUp(app);
  await row.focus();
  await app.keyboard.press('Shift+Tab');
  await app.keyboard.press('Tab');
  await expect(row).toBeFocused();
  // Its letters stand in place of its time.
  await expect(row.locator('.rkeys kbd:visible', { hasText: 'E' })).toHaveCount(1);

  await app.keyboard.press('e');
  await expect(row).toHaveCount(0);
  await expect(counted).toHaveText(String(count - 1));
  // The focus goes on to the next row.
  await expect(sessions(app).locator('.srow:focus')).toHaveCount(1);

  await app.keyboard.press('Control+z');
  await expect(row).toBeVisible();
  await expect(counted).toHaveText(String(count));
});

test('Undo scrolls to the row that comes back', async ({ app }) => {
  const { row, button } = await setUp(app);
  await row.hover();
  await button.click();
  await expect(row).toHaveCount(0);

  await meridian(app).hover();
  await app.mouse.wheel(0, 5000);
  await expect(meridian(app).locator('.srow').first()).not.toBeInViewport();

  await app.keyboard.press('Control+z');
  await expect(row).toBeInViewport();
});

test('the toast leaves after five seconds', async ({ app }) => {
  await app.clock.install();
  const { row, button } = await setUp(app);
  await row.hover();
  await button.click();
  await expect(toast(app)).toBeVisible();
  await app.clock.runFor(4500);
  await expect(toast(app)).toBeVisible();
  await app.clock.runFor(600);
  await expect(toast(app)).toHaveCount(0);
});

test('an open session gives way to the bot chat, and Undo opens it again', async ({ app }) => {
  const { name, row, button } = await setUp(app);
  await row.click();
  await expect(title(app)).toContainText(name);
  await row.hover();
  await button.click();
  await expect(title(app)).toHaveText('Orbit');

  await app.keyboard.press('Control+z');
  await expect(title(app)).toContainText(name);
});

test('a working row and the bot chat have no button', async ({ app }) => {
  await setUp(app);
  const working = sessions(app).locator('.srw:has(.srow[data-mark="work"])').first();
  await working.hover();
  await expect(working.locator('.arch')).toHaveCount(0);
  await expect(sessions(app).locator('.bcrow ~ .arch')).toHaveCount(0);

  // E on it says why, with nothing to undo.
  await working.locator('.srow').focus();
  await app.keyboard.press('e');
  await expect(toast(app)).toHaveText('Working. Stop it first');
  await expect(working.locator('.srow')).toBeVisible();
});
