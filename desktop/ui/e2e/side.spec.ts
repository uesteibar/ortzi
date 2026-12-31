// The sidebar at the right: the same columns mirrored, on a choice that stays. Left is the default.
import { readFileSync } from 'node:fs';
import type { Locator, Page } from '@playwright/test';
import { botRow, bots, expect, slowHistory, test } from './harness';
import { installTauri } from './tauriFake';

const main = (page: Page) => page.getByRole('main');
const sessions = (page: Page) => page.locator('.col2');
const header = (page: Page) => page.locator('header.chead');
const title = (page: Page) => main(page).getByRole('heading', { level: 1 });
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const finder = (page: Page) => page.getByRole('dialog', { name: 'Search' });
const toggle = (page: Page) => header(page).getByRole('button', { name: /the sessions of/ });
const toast = (page: Page) => page.locator('.toast');
const box = async (at: Locator) => (await at.boundingBox())!;

type Side = 'left' | 'right';
const command = (side: Side) => `Move the sidebar to the ${side}`;

/** Moves the sidebar with the finder's command, by the keys alone. */
async function move(page: Page, side: Side) {
  await page.keyboard.press('Control+k');
  await page.keyboard.type(command(side));
  await expect(finder(page).getByRole('option', { name: command(side) })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(finder(page)).toHaveCount(0);
}

/** Where each column stands: its left edge and its width. */
async function columns(page: Page) {
  const at = async (column: Locator) => {
    const { x, width } = await box(column);
    return { x, width };
  };
  return { bots: await at(bots(page)), sessions: await at(sessions(page)), chat: await at(main(page)) };
}

/** The columns stand in this order from edge to edge. The sessions column may be in motion. */
async function expectInOrder(page: Page, order: (keyof Awaited<ReturnType<typeof columns>>)[]) {
  const window = page.viewportSize()!.width;
  await expect
    .poll(async () => {
      const all = await columns(page);
      let edge = 0;
      // How far each column begins from where the one before it ends, then the last from the edge.
      const gaps = order.map((name) => {
        const gap = all[name].x - edge;
        edge = all[name].x + all[name].width;
        return gap;
      });
      return [...gaps, window - edge].map((gap) => Math.round(gap) + 0);
    })
    .toEqual([0, 0, 0, 0]);
}

const expectAtLeft = (page: Page) => expectInOrder(page, ['bots', 'sessions', 'chat']);
const expectAtRight = (page: Page) => expectInOrder(page, ['chat', 'sessions', 'bots']);

async function openOrbit(page: Page) {
  await botRow(page, 'Orbit').click();
  await expect(title(page)).toHaveText('Orbit');
}

test('the finder moves the whole sidebar to the right and back, in every shape of it', async ({
  app,
}) => {
  await app.setViewportSize({ width: 1280, height: 800 });
  await openOrbit(app);
  await expect.poll(async () => (await box(sessions(app))).width).toBe(252);
  await expectAtLeft(app);
  const before = await columns(app);

  await app.keyboard.press('Control+k');
  await app.keyboard.type('Move the sidebar');
  await expect(finder(app).getByRole('option', { name: /Move the sidebar/ })).toHaveText([
    command('right'),
  ]);
  await app.keyboard.press('Escape');

  await move(app, 'right');
  // At once: no column slides to its place.
  expect((await box(main(app))).x).toBe(0);
  const mirrored = await box(bots(app));
  expect(mirrored.x + mirrored.width).toBe(1280);
  await expectAtRight(app);
  await expect(bots(app)).toHaveCSS('border-left-width', '1px');
  await expect(bots(app)).toHaveCSS('border-right-width', '0px');

  await app.keyboard.press('Control+b');
  await expect.poll(async () => (await box(bots(app))).width).toBe(272);
  await expectAtRight(app);
  await app.keyboard.press('Control+.');
  await expect.poll(async () => (await box(sessions(app))).width).toBe(0);
  await expectAtRight(app);
  await app.keyboard.press('Control+b');
  await expect.poll(async () => (await box(bots(app))).width).toBe(80);
  await expectAtRight(app);
  await app.keyboard.press('Control+.');
  await expect.poll(async () => (await box(sessions(app))).width).toBe(252);

  await move(app, 'left');
  await expectAtLeft(app);
  await expect.poll(() => columns(app)).toEqual(before);
});

test('the side is there after a reload, and a stored side that is not right is left', async ({
  app,
}) => {
  await openOrbit(app);
  await move(app, 'right');
  await app.reload();
  await expect(title(app)).toHaveText('Orbit');
  await expectAtRight(app);

  await app.evaluate(() => {
    const kept = JSON.parse(localStorage.getItem('ortzi.ui')!) as object;
    localStorage.setItem('ortzi.ui', JSON.stringify({ ...kept, side: 'middle' }));
  });
  await app.reload();
  await expect(title(app)).toHaveText('Orbit');
  await expectAtLeft(app);
  // And it is offered as any left sidebar is.
  await move(app, 'right');
});

test('a change of side keeps the chat as it is: what he typed, his place and the request', async ({
  app,
}) => {
  await botRow(app, 'Sentinel').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /Home server migration log/ })
    .click();
  await expect(title(app)).toHaveText(/Home server migration log/);
  await field(app).fill('Half a thought');
  const scroll = main(app).locator('.scroll');
  // In the middle of the history, away from both ends.
  await scroll.evaluate((node) => node.scrollTo(0, node.scrollHeight / 2));
  const place = () => scroll.evaluate((node) => node.scrollTop);
  await expect.poll(place).toBeGreaterThan(100);
  const before = await place();
  const held = await Promise.all([field(app).elementHandle(), scroll.elementHandle()]);

  await move(app, 'right');
  await expectAtRight(app);
  // The same field and the same list: the chat did not mount again.
  for (const node of held) expect(await node!.evaluate((one) => one.isConnected)).toBe(true);
  await expect(field(app)).toHaveValue('Half a thought');
  await expect.poll(place).toBe(before);

  await app.keyboard.press('Control+j');
  const request = main(app).getByRole('group', { name: /waiting for you$/ });
  await expect(request).toBeVisible();
  const card = await request.elementHandle();
  await move(app, 'left');
  expect(await card!.evaluate((one) => one.isConnected)).toBe(true);
});

test('with the sidebar at the right the arrows between the columns follow the screen', async ({
  app,
}) => {
  await openOrbit(app);
  await move(app, 'right');
  const list = app.getByRole('complementary', { name: 'Sessions' });
  const bot = botRow(app, 'Orbit');

  await bot.focus();
  // Nothing stands to the right of the bots.
  await app.keyboard.press('ArrowRight');
  await expect(bot).toBeFocused();
  await app.keyboard.press('ArrowLeft');
  await expect(list.locator('[data-row]:focus')).toHaveCount(1);
  await app.keyboard.press('ArrowRight');
  await expect(bot).toBeFocused();

  // On a project header they still fold and open.
  const project = list.getByRole('region', { name: 'Meridian' }).locator('.gh');
  await project.focus();
  await app.keyboard.press('ArrowLeft');
  await expect(project).toHaveAttribute('aria-expanded', 'false');
  await app.keyboard.press('ArrowRight');
  await expect(project).toHaveAttribute('aria-expanded', 'true');
  await expect(project).toBeFocused();
});

test('with the sidebar at the right the card and the panels open towards the chat', async ({
  app,
}) => {
  await openOrbit(app);
  await move(app, 'right');
  const edge = (await box(bots(app))).x;
  // As at the left, mirrored: 12px beside its own button, and clear of the bots.
  const besideIts = async (button: Locator, at: Locator) => {
    await expect(at).toBeVisible();
    await expect(at).toHaveCSS('animation-name', 'from-right');
    const end = async () => (await box(at)).x + (await box(at)).width;
    const anchor = (await box(button)).x;
    await expect.poll(async () => Math.round(anchor - (await end()))).toBe(12);
    expect(await end()).toBeLessThanOrEqual(edge);
    expect((await box(at)).x).toBeGreaterThanOrEqual(0);
  };

  await botRow(app, 'Juno').hover();
  await besideIts(botRow(app, 'Juno'), app.getByRole('tooltip'));
  await app.mouse.move(100, 400);
  await expect(app.getByRole('tooltip')).toHaveCount(0);

  const needs = app.getByRole('button', { name: /^Needs you: \d/ });
  await needs.click();
  await besideIts(needs, app.getByRole('dialog', { name: 'Needs you' }));
  await app.keyboard.press('Escape');
  const pinned = app.getByRole('button', { name: 'Pinned', exact: true });
  await pinned.click();
  await besideIts(pinned, app.getByRole('dialog', { name: 'Pinned' }));
});

test('a panel or a card that is open does not stay at the old side', async ({ app }) => {
  await openOrbit(app);
  await app.getByRole('button', { name: /^Needs you: \d/ }).click();
  await expect(app.getByRole('dialog', { name: 'Needs you' })).toBeVisible();
  await move(app, 'right');
  await expect(app.getByRole('dialog', { name: 'Needs you' })).toHaveCount(0);

  await botRow(app, 'Juno').hover();
  await expect(app.getByRole('tooltip')).toBeVisible();
  await move(app, 'left');
  await expect(app.getByRole('tooltip')).toHaveCount(0);
});

test('with the sidebar at the right the toast stands at the foot of the sessions, else beside the bots', async ({
  app,
}) => {
  await openOrbit(app);
  const list = app.getByRole('complementary', { name: 'Sessions' });
  await list.locator('.srow', { hasText: 'MER-366' }).click();
  await expect(title(app)).toContainText('MER-366');
  await app.keyboard.press('Control+k');
  await app.keyboard.type('Archive');
  await app.keyboard.press('Enter');
  await expect(toast(app)).toContainText('Archived');
  const atSessions = async () => (await box(toast(app))).x - (await box(sessions(app))).x;
  await expect.poll(atSessions).toBe(8);

  // A toast that shows goes to the other side with its column.
  await move(app, 'right');
  await expect.poll(atSessions).toBe(8);
  await move(app, 'left');
  await expect.poll(atSessions).toBe(8);
  await move(app, 'right');

  await app.keyboard.press('Control+z');
  await expect(toast(app)).toHaveCount(0);
  await app.keyboard.press('Control+.');
  await expect.poll(async () => (await box(sessions(app))).width).toBe(0);
  await app.keyboard.press('Control+k');
  await app.keyboard.type('Archive');
  await app.keyboard.press('Enter');
  await expect(toast(app)).toContainText('Archived');
  await expect
    .poll(async () => (await box(bots(app))).x - (await box(toast(app))).x - (await box(toast(app))).width)
    .toBe(8);
});

test('the button that hides the sessions stands beside its column', async ({ app }) => {
  await openOrbit(app);
  const last = header(app).getByRole('button').last();
  const atStart = async () => (await box(toggle(app))).x - (await box(header(app))).x;
  const atEnd = async () => {
    const [button, head] = [await box(toggle(app)), await box(header(app))];
    return head.x + head.width - button.x - button.width;
  };

  expect(await atStart()).toBeLessThanOrEqual(12);
  await expect(toggle(app).locator('.lucide-panel-left')).toBeVisible();

  await move(app, 'right');
  await expect(toggle(app).locator('.lucide-panel-right')).toBeVisible();
  await expect(last).toHaveAccessibleName('Hide the sessions of Orbit');
  expect(await atEnd()).toBeLessThanOrEqual(12);

  await toggle(app).click();
  await expect.poll(async () => (await box(sessions(app))).width).toBe(0);
  await expect(main(app).getByRole('navigation', { name: 'Breadcrumb' })).toBeVisible();
  await expect(toggle(app)).toHaveAccessibleName('Show the sessions of Orbit');
  expect(await atEnd()).toBeLessThanOrEqual(12);
  await toggle(app).click();

  await app.keyboard.press('Alt+n');
  await expect(title(app)).toHaveText('New session');
  await expect(last).toHaveAccessibleName('Hide the sessions of Orbit');
  expect(await atEnd()).toBeLessThanOrEqual(12);
});

interface Config {
  app: { windows: { trafficLightPosition: { x: number; y: number } }[] };
}
const config = JSON.parse(
  readFileSync(new URL('../../app/tauri.conf.json', import.meta.url), 'utf8'),
) as Config;
/** Where the three window buttons of macOS end. */
const BUTTONS_END = config.app.windows[0]!.trafficLightPosition.x + 54;

async function openApp(page: Page, site: string, core: string, platform: string) {
  await page.addInitScript(
    (value) => Object.defineProperty(navigator, 'platform', { get: () => value }),
    platform,
  );
  await installTauri(page, { bridge: core, token: 'any', keychain: true });
  await page.goto(site);
  await page.getByRole('button', { name: 'Try the demo' }).click();
  await openOrbit(page);
}

/** Where the first thing of the chat header begins. */
const headerStart = async (page: Page) => (await box(header(page).locator(':scope > *').first())).x;
const fullScreen = (page: Page, on: boolean) => page.evaluate(`window.setFullScreen(${on})`);

test('on the Mac at the right every header of the pane clears the window buttons', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const history = await slowHistory(page, core);
  await openApp(page, site, core, 'MacIntel');
  const firstBot = async () => (await box(bots(page).getByRole('button').first())).y;
  const underButtons = await firstBot();
  await move(page, 'right');
  await expectAtRight(page);

  // The bots need no room for the buttons any more, and the two strips still drag the window.
  await expect(page.locator('.winbar')).toBeHidden();
  expect(await firstBot()).toBeLessThan(underButtons);
  for (const strip of [header(page), page.locator('.c2head')]) {
    await expect(strip).toHaveAttribute('data-tauri-drag-region', 'deep');
  }

  const clears = async () => {
    expect(await headerStart(page)).toBeGreaterThanOrEqual(BUTTONS_END);
    await fullScreen(page, true);
    await expect.poll(() => headerStart(page)).toBeLessThan(BUTTONS_END);
    await fullScreen(page, false);
    await expect.poll(() => headerStart(page)).toBeGreaterThanOrEqual(BUTTONS_END);
  };
  await clears();
  await page.keyboard.press('Alt+n');
  await expect(title(page)).toHaveText('New session');
  await clears();
  history.hold();
  await botRow(page, 'Juno').click();
  await expect(main(page).getByText('Loading…')).toBeVisible();
  await clears();
  history.arrive();
  await expect(title(page)).toHaveText('Juno');

  // At the left again, as before.
  await move(page, 'left');
  expect(await firstBot()).toBe(underButtons);
  expect(await headerStart(page)).toBeLessThan(BUTTONS_END + (await box(main(page))).x);
});

test('the other systems have no room for window buttons at the right', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await openApp(page, site, core, 'Linux x86_64');
  await move(page, 'right');
  await expectAtRight(page);
  expect(await headerStart(page)).toBeLessThan(BUTTONS_END);
});
