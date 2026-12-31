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
    await app.getByTitle('Model, effort and approvals', { exact: true }).click();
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
  const name = composer.locator('[data-act="model"] .mdl');
  /** Whether the model's name is drawn whole: the effort after it is what the chip cuts first. */
  const whole = () =>
    name.evaluate((node) => {
      const run = node.parentElement!;
      const room = run.getBoundingClientRect().right - node.getBoundingClientRect().right;
      const ellipsis = 12;
      return run.scrollWidth <= run.clientWidth || room >= ellipsis;
    });
  const chip = composer.locator('[data-act="model"]');
  const shield = chip.locator('.lucide-shield-off');
  const approve = async (choice: string) => {
    await chip.click();
    await app.getByRole('button', { name: /^Approvals/ }).click();
    await app.getByRole('radiogroup', { name: /^Approvals/ }).getByRole('radio', { name: choice }).click();
    await app.keyboard.press('Escape');
  };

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
    expect(await whole()).toBe(true);

    await field.fill('Also check the old links'); // Queue joins the row
    await expect(app.locator('.qbtn')).toBeEnabled();
    await expect.poll(outside).toEqual([]);
    expect(await whole()).toBe(true);

    // Approvals that are Off put a shield in the chip. A long name is what gives way to it.
    await approve('Off');
    await expect(shield).toBeVisible();
    const real = (await name.textContent())!;
    await name.evaluate((node) => {
      node.textContent = 'A model with a name far longer than the row has room for';
    });
    await expect.poll(outside).toEqual([]);
    const cut = await chip.evaluate((node) => {
      const box = node.getBoundingClientRect();
      return [...node.children]
        .filter((part) => !part.classList.contains('cut'))
        .filter((part) => {
          const at = part.getBoundingClientRect();
          return at.width === 0 || at.left < box.left || at.right > box.right;
        }).length;
    });
    expect(cut).toBe(0); // the shield and the chevron stay whole
    // React does not write over a name that did not change: put it back for the other side.
    await name.evaluate((node, text) => (node.textContent = text), real);
    await approve('Ask');
    await expect(shield).toHaveCount(0);
  }
});

test('each page of the drop-down fits the smallest window, with all its choices in sight', async ({
  app,
}) => {
  await app.setViewportSize({ width: 900, height: 600 });
  await botRow(app, 'Orbit').click();
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Orbit');
  await app.getByTitle('Model, effort and approvals', { exact: true }).click();

  const pop = app.locator('.pop');
  /** How much of the page is out of sight, once the drop-down has the height of it. */
  const hidden = () =>
    pop.locator('.cpage').evaluate((node) => node.scrollHeight - node.clientHeight);
  await expect(pop.getByRole('slider').locator('i')).toHaveCount(9);
  await expect(pop).toBeInViewport({ ratio: 1 });
  await expect.poll(hidden).toBeLessThanOrEqual(0);

  await pop.getByRole('button', { name: /^Approvals/ }).click();
  await expect(pop.getByRole('radio')).toHaveCount(3);
  await expect.poll(hidden).toBeLessThanOrEqual(0);
  await expect(pop).toBeInViewport({ ratio: 1 });
  for (const mode of await pop.getByRole('radio').all()) {
    await expect(mode).toBeInViewport({ ratio: 1 });
  }

  // The models scroll, and have room of their own.
  await app.keyboard.press('Control+Shift+M');
  await expect.poll(() => app.locator('.pm-list').evaluate((node) => node.clientHeight)).toBeGreaterThan(200);
  await expect(pop).toBeInViewport({ ratio: 1 });
});
