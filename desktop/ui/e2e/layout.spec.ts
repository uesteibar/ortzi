import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

/** Nothing is wider than its place: not the page, and no scrolling area in it. */
function tooWide(app: Page) {
  return app.evaluate(() =>
    [document.documentElement, ...document.querySelectorAll('.app, .col1, .c2list, .main, .scroll, .foot')]
      .filter((node) => node.scrollWidth > node.clientWidth)
      .map((node) => `${node.tagName}.${node.className}: ${node.scrollWidth} > ${node.clientWidth}`),
  );
}

for (const size of [
  { width: 1440, height: 900 },
  { width: 1280, height: 800 },
]) {
  test(`no horizontal overflow at ${size.width}×${size.height}`, async ({ app }) => {
    await app.setViewportSize(size);
    for (const name of ['Juno', 'Orbit', 'Civic']) {
      await botRow(app, name).click();
      await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText(name);
      expect(await tooWide(app)).toEqual([]);
    }
    await botRow(app, 'Orbit').click();
    for (const title of [/MER-377/, /MER-378/]) {
      await app.getByRole('complementary').getByRole('button', { name: title }).click();
      await expect(app.getByRole('textbox', { name: 'Message' })).toBeVisible();
      await expect(app.getByRole('main').locator('.row').first()).toBeVisible();
      expect(await tooWide(app)).toEqual([]);
    }
    await app.getByRole('button', { name: 'Show the bots as a list' }).click();
    // The column widens in 180 ms.
    await expect.poll(() => tooWide(app)).toEqual([]);
  });

  test(`what opens over the screen stays inside it at ${size.width}×${size.height}`, async ({
    app,
  }) => {
    await app.setViewportSize(size);
    await botRow(app, 'Orbit').click();
    await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Orbit');
    const inside = async (selector: string) => {
      const element = app.locator(selector);
      await expect(element).toBeVisible();
      await expect(element).toBeInViewport({ ratio: 1 });
      expect(await element.evaluate((node) => node.scrollWidth <= node.clientWidth)).toBe(true);
      expect(await tooWide(app)).toEqual([]);
    };

    await app.keyboard.press('Control+k');
    await inside('.finder-p');
    await app.keyboard.type('saved');
    await expect(app.locator('.f-more')).not.toHaveCount(0);
    await inside('.finder-p');
    await app.keyboard.press('Escape');

    await app.keyboard.press('Alt+Shift+N');
    await inside('.finder-p');
    await app.keyboard.press('Escape');

    await app.keyboard.press('Alt+n');
    await inside('.chead');
    await app.getByTitle('Model', { exact: true }).click();
    await inside('.pop');
    await app.keyboard.press('Escape');
    await app.getByTitle('Effort', { exact: true }).click();
    await inside('.pop');
    await app.keyboard.press('Escape');
    await app.keyboard.press('Escape');

    const row = app.locator('.srw.can').first();
    await row.hover();
    await row.locator('.arch').click();
    await inside('.toast');
  });
}

test('in the smallest window the composer keeps its buttons and the model name while a turn runs', async ({
  app,
}) => {
  await app.setViewportSize({ width: 900, height: 600 }); // `minWidth` and `minHeight` of the app
  await botRow(app, 'Orbit').click();
  await app.getByRole('complementary').getByRole('button', { name: /MER-378/ }).click();
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toContainText('MER-378');
  await app.getByRole('textbox', { name: 'Message' }).fill('Also check the old links');
  await expect(app.locator('.qbtn')).toBeEnabled();

  const row = app.locator('.crow');
  expect(await row.evaluate((node) => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(0);
  const model = row.locator('.chip .cut');
  expect(await model.evaluate((node) => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(0);
});
