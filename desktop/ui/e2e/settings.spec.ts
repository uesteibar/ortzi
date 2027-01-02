// The Settings panel: the ways in, its rows, and the ways out. What leaves a gateway is also in
// `connect.spec.ts`.
import type { Page } from '@playwright/test';
import { botRow, bots, expect, test } from './harness';
import { installTauri, type FakeApp } from './tauriFake';

const settings = (page: Page) => page.getByRole('dialog', { name: 'Settings' });
const finder = (page: Page) => page.getByRole('dialog', { name: 'Search' });
const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const mark = (page: Page) => bots(page).getByRole('button', { name: 'Ortzi' });
const button = (page: Page, name: string) =>
  settings(page).getByRole('button', { name, exact: true });
const side = (page: Page, name: 'Left' | 'Right') => settings(page).getByRole('radio', { name });
const size = (page: Page) => settings(page).getByRole('status', { name: 'Text size' });
const chooseInMenu = (page: Page) => page.evaluate('window.chooseSettings()');

/** The panel has these sections and these controls, and no other. */
async function expectRows(page: Page, sections: string[], buttons: string[]) {
  await expect(settings(page).getByRole('heading')).toHaveText(['Settings', ...sections]);
  const found = settings(page).getByRole('button');
  await expect(found).toHaveCount(buttons.length);
  for (const [at, name] of buttons.entries()) await expect(found.nth(at)).toHaveAccessibleName(name);
  await expect(settings(page).getByRole('radiogroup')).toHaveAccessibleName('Sidebar');
  await expect(settings(page).getByRole('radio')).toHaveText(['Left', 'Right']);
}

const LAYOUT_BUTTONS = ['Smaller text', 'Larger text'];

test('Settings opens with ⌘, and from the finder, with the layout and no more in a browser', async ({
  app,
}) => {
  await expect(botRow(app, 'Orbit')).toBeVisible();
  await app.keyboard.press('Control+,');
  await expectRows(app, ['Layout'], LAYOUT_BUTTONS);
  // The app's menu and the page can both hear the chord: twice is still open.
  await app.keyboard.press('Control+,');
  await expect(settings(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(settings(app)).toHaveCount(0);

  await app.keyboard.press('Control+k');
  await app.keyboard.type('Settings');
  await expect(finder(app).getByRole('option', { name: 'Settings' })).toBeVisible();
  await app.keyboard.press('Enter');
  await expect(finder(app)).toHaveCount(0);
  await expect(settings(app)).toBeVisible();
});

test('Settings closes with Esc and with a press outside, and gives the focus back', async ({
  app,
}) => {
  await botRow(app, 'Orbit').click();
  await field(app).fill('Half a thought');
  await field(app).focus();

  await app.keyboard.press('Control+,');
  await expect(settings(app)).toBeFocused();
  // A press inside keeps it.
  await settings(app).getByRole('heading', { name: 'Layout' }).click();
  await expect(settings(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(settings(app)).toHaveCount(0);
  await expect(field(app)).toBeFocused();

  await app.keyboard.press('Control+,');
  await app.mouse.click(20, 20);
  await expect(settings(app)).toHaveCount(0);
  await expect(field(app)).toBeFocused();

  await app.keyboard.press('Control+k');
  await app.keyboard.type('Settings');
  await app.keyboard.press('Enter');
  await expect(settings(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(field(app)).toBeFocused();
  await expect(field(app)).toHaveValue('Half a thought');
});

test('the side of the sidebar is chosen in Settings, over a chat that stays', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await field(app).fill('Half a thought');
  const typed = await field(app).elementHandle();
  const start = async () => (await main(app).boundingBox())!.x;

  await app.keyboard.press('Control+,');
  await expect(side(app, 'Left')).toBeChecked();
  await side(app, 'Right').click();
  // At once, behind the panel that stays.
  await expect(side(app, 'Right')).toBeChecked();
  await expect.poll(start).toBe(0);
  await expect(settings(app)).toBeVisible();

  // The arrows choose, as in any group of radio buttons.
  await side(app, 'Right').press('ArrowLeft');
  await expect(side(app, 'Left')).toBeChecked();
  await expect(side(app, 'Left')).toBeFocused();
  await expect.poll(start).toBeGreaterThan(0);
  await side(app, 'Left').press('ArrowRight');
  await expect.poll(start).toBe(0);

  await app.keyboard.press('Escape');
  expect(await typed!.evaluate((one) => one.isConnected)).toBe(true);
  await expect(field(app)).toHaveValue('Half a thought');
});

test('the text size is stepped in Settings, as far as the steps go', async ({ app }) => {
  await expect(botRow(app, 'Orbit')).toBeVisible();
  const used = () =>
    app.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--chat-text'));
  await app.keyboard.press('Control+,');
  await expect(size(app)).toHaveText('15');

  await button(app, 'Larger text').click();
  await expect(size(app)).toHaveText('16');
  expect(await used()).toBe('16px');

  const smaller = button(app, 'Smaller text');
  for (const step of ['15', '14', '13']) {
    await smaller.click();
    await expect(size(app)).toHaveText(step);
  }
  await expect(smaller).toBeDisabled();

  const larger = button(app, 'Larger text');
  for (const step of ['14', '15', '16', '17', '19', '21', '24']) {
    await larger.click();
    await expect(size(app)).toHaveText(step);
  }
  await expect(larger).toBeDisabled();
  await expect(smaller).toBeEnabled();
});

test.describe('in the app', () => {
  const start = async (page: Page, site: string, core: string, release?: FakeApp['release']) => {
    await installTauri(page, { bridge: core, token: 'any', keychain: true, release });
    await page.goto(site);
  };
  const demo = async (page: Page) => {
    await page.getByRole('button', { name: 'Try the demo' }).click();
    await expect(botRow(page, 'Orbit')).toBeVisible();
  };

  test('the Ortzi mark opens Settings, and takes the focus back', async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    await start(page, site, core);
    await demo(page);
    await mark(page).click();
    await expectRows(
      page,
      ['Layout', 'Demo', 'Notifications'],
      [...LAYOUT_BUTTONS, 'Leave the demo'],
    );
    await page.keyboard.press('Escape');
    await expect(settings(page)).toHaveCount(0);
    await expect(mark(page)).toBeFocused();
  });

  test('a way out of the gateway that fails is said in Settings', async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    await start(page, site, core);
    await demo(page);
    await page.evaluate(() => Object.assign(window, { leaveFailure: 'The keychain is locked' }));
    await mark(page).click();
    await button(page, 'Leave the demo').click();
    await expect(settings(page).getByRole('alert')).toHaveText('The keychain is locked');
    await expect(settings(page)).toBeVisible();
  });

  test('the menu of the Mac opens Settings, and twice does not close it', async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    await start(page, site, core);
    await demo(page);
    await chooseInMenu(page);
    await expect(settings(page)).toBeVisible();
    await chooseInMenu(page);
    await page.keyboard.press('Control+,');
    await expect(settings(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(settings(page)).toHaveCount(0);
  });

  test('on the Connect screen the menu opens Settings with no gateway', async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    await start(page, site, core);
    await expect(page.getByText('Connect to your Hermes gateway.')).toBeVisible();
    await chooseInMenu(page);
    await expectRows(page, ['Layout'], LAYOUT_BUTTONS);
    await page.keyboard.press('Escape');
    await expect(settings(page)).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Try the demo' })).toBeVisible();
  });

  test('with an updater, what is new and the check open over Settings and return to it', async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    await start(page, site, core, { version: '0.2.0' });
    await demo(page);
    await mark(page).click();
    await expectRows(
      page,
      ['Layout', 'Demo', 'Notifications', 'About'],
      [...LAYOUT_BUTTONS, 'Leave the demo', 'What’s new', 'Check for updates'],
    );
    await expect(settings(page)).toContainText('Ortzi 0.2.0');

    const news = page.getByRole('dialog', { name: 'What’s new' });
    await button(page, 'What’s new').click();
    await expect(news).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(news).toHaveCount(0);
    await expect(button(page, 'What’s new')).toBeFocused();

    const answer = page.getByRole('dialog', { name: 'Updates' });
    await button(page, 'Check for updates').click();
    await expect(answer).toContainText('is the newest version');
    await answer.getByRole('button', { name: 'Close' }).click();
    await expect(answer).toHaveCount(0);
    await expect(button(page, 'Check for updates')).toBeFocused();
    await expect(settings(page)).toBeVisible();
  });
});
