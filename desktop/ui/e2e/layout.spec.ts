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

test('with the bots as names, every control of the composer stays inside it at 900 px', async ({
  app,
}) => {
  await app.setViewportSize({ width: 900, height: 600 });
  await botRow(app, 'Orbit').click();
  await app.getByRole('complementary').getByRole('button', { name: /MER-378/ }).click();
  const field = app.getByRole('textbox', { name: 'Message' });
  const composer = app.locator('.composer');
  const stop = app.getByRole('main').getByRole('button', { name: 'Stop', exact: true });
  /** The controls that reach out of the composer, by name. */
  const outside = () =>
    composer.evaluate((node) => {
      const box = node.getBoundingClientRect();
      return [...node.querySelectorAll('button')]
        .filter((control) => {
          const at = control.getBoundingClientRect();
          return at.left < box.left - 0.5 || at.right > box.right + 0.5;
        })
        .map((control) => control.getAttribute('aria-label') ?? control.textContent);
    });
  /** The room that the model's name has on screen. */
  const named = () => composer.locator('[data-act="model"] .cut').evaluate((n) => n.clientWidth);

  await app.keyboard.press('Control+b'); // the bots as names
  await expect
    .poll(async () => (await app.getByRole('navigation', { name: 'Bots' }).boundingBox())!.width)
    .toBe(272);

  for (const side of ['left', 'right']) {
    if (side === 'right') {
      await app.keyboard.press('Control+k');
      await app.keyboard.type('Move the sidebar to the right');
      await app.keyboard.press('Enter');
    }
    await field.fill('');
    await expect(stop).toBeVisible();
    await expect.poll(outside).toEqual([]);
    await stop.click({ trial: true }); // nothing lies over it
    expect(await named()).toBeGreaterThanOrEqual(40);

    await field.fill('Also check the old links'); // Queue joins the row
    await expect(app.locator('.qbtn')).toBeEnabled();
    await expect.poll(outside).toEqual([]);
    expect(await named()).toBeGreaterThanOrEqual(40);
  }
});
