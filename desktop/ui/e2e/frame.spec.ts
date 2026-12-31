// The Mac app has no title bar of its own. A browser cannot show the real frame: proven here are the
// configured place of the window buttons against the layout, what drags the window, and the space
// under the buttons.
import { readFileSync } from 'node:fs';
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, test } from './harness';
import { installTauri } from './tauriFake';

interface Config {
  app: { windows: { trafficLightPosition: { x: number; y: number } }[] };
}
const config = JSON.parse(
  readFileSync(new URL('../../app/tauri.conf.json', import.meta.url), 'utf8'),
) as Config;
const buttons = config.app.windows[0]!.trafficLightPosition;
/** The three window buttons of macOS together. */
const BUTTONS = { width: 54, height: 16 };

const bots = (page: Page) => page.getByRole('navigation', { name: 'Bots' });
const firstControl = (page: Page) => bots(page).getByRole('button').first();
const box = async (at: Locator) => (await at.boundingBox())!;
const fullScreen = (page: Page, on: boolean) => page.evaluate(`window.setFullScreen(${on})`);

async function open(page: Page, site: string, core: string, platform: string) {
  await page.addInitScript(
    (value) => Object.defineProperty(navigator, 'platform', { get: () => value }),
    platform,
  );
  await installTauri(page, { bridge: core, token: 'any', keychain: true });
  await page.goto(site);
}

async function demo(page: Page) {
  await page.getByRole('button', { name: 'Try the demo' }).click();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await botRow(page, 'Orbit').click();
  await expect(page.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Orbit');
}

/** What drags the window, by its class. */
const strips = (page: Page) =>
  page.locator('[data-tauri-drag-region]').evaluateAll((all) => all.map((one) => one.className));

test('on the Mac the window buttons have the top of the bots column to themselves', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await page.setViewportSize({ width: 900, height: 420 });
  await open(page, site, core, 'MacIntel');
  await demo(page);

  const under = buttons.y + BUTTONS.height;
  expect((await box(bots(page))).width).toBeGreaterThanOrEqual(buttons.x + BUTTONS.width);
  expect((await box(firstControl(page))).y).toBeGreaterThanOrEqual(under);
  // The other columns run to the top edge.
  expect((await box(page.locator('.c2head'))).y).toBe(0);
  expect((await box(page.locator('.chead'))).y).toBe(0);

  // Nothing scrolls under the buttons.
  const strip = page.locator('.winbar');
  await bots(page).evaluate((column) => column.scrollTo(0, column.scrollHeight));
  expect(await bots(page).evaluate((column) => column.scrollTop)).toBeGreaterThan(0);
  expect(await box(strip)).toMatchObject({ y: 0 });
  expect((await box(strip)).height).toBeGreaterThanOrEqual(under);
});

test('in full screen, where the buttons are hidden, their space closes', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, 'MacIntel');
  await demo(page);
  const below = (await box(firstControl(page))).y;

  await fullScreen(page, true);
  await expect(page.locator('.winbar')).toBeHidden();
  expect((await box(firstControl(page))).y).toBeLessThan(buttons.y);

  await fullScreen(page, false);
  await expect(page.locator('.winbar')).toBeVisible();
  expect((await box(firstControl(page))).y).toBe(below);
});

test('on the Mac the top strip of each column drags the window', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, 'MacIntel');
  expect(await strips(page)).toEqual(['winstrip']);

  await demo(page);
  expect(await strips(page)).toEqual(['winbar', 'c2head', 'chead']);
  // "deep": the whole strip drags, and Tauri leaves a press on a control in it to the control.
  for (const strip of await page.locator('[data-tauri-drag-region]').all()) {
    await expect(strip).toHaveAttribute('data-tauri-drag-region', 'deep');
  }
  await page.keyboard.press('Alt+n');
  await expect(page.locator('.say')).toBeVisible();
  expect(await strips(page)).toEqual(['winbar', 'c2head', 'chead']);
});

test('on the Mac the running tasks take presses in the strip, and their list drags nothing', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, 'MacIntel');
  await demo(page);
  await page.getByRole('complementary', { name: 'Sessions' }).locator('.srow', { hasText: 'MER-378' }).click();

  // A button in a "deep" strip keeps its press.
  const header = page.locator('header.chead[data-tauri-drag-region]');
  await header.getByRole('button', { name: /tasks? running$/ }).click();
  const list = page.getByRole('list', { name: 'Running tasks' });
  await expect(list).toBeVisible();
  // Its rows are not buttons to Tauri: in the strip, a press on one would drag the window.
  expect(await list.evaluate((el) => el.closest('[data-tauri-drag-region]'))).toBeNull();
});

test('the other systems keep their title bar and their layout', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, 'Linux x86_64');
  await demo(page);
  expect(await strips(page)).toEqual([]);
  await expect(page.locator('.winbar')).toHaveCount(0);
  expect((await box(firstControl(page))).y).toBeLessThan(buttons.y);
});
