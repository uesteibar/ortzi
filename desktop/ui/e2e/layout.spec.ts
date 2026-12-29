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
}
