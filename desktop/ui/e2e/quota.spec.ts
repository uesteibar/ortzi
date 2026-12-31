// The quota of the AI providers: the meter at the foot of the bots, and the tally beside them.
import type { Locator, Page } from '@playwright/test';
import type { QuotaBlock } from '../../../core/bindings/ts/QuotaBlock';
import { botRow, bots, expect, test } from './harness';
import { installTauri } from './tauriFake';

const meter = (page: Page) => bots(page).getByRole('button', { name: /^Quota\./ });
const bars = (page: Page) => meter(page).locator('svg > *');
const panel = (page: Page) => page.getByRole('dialog', { name: 'Quota' });
const block = (page: Page, name: string) =>
  panel(page).getByRole('region', { name, exact: true });
const finder = (page: Page) => page.getByRole('dialog', { name: 'Search' });
const box = async (at: Locator) => (await at.boundingBox())!;
const asList = (page: Page) =>
  page.getByRole('button', { name: 'Show the bots as a list' }).click();

async function fromFinder(page: Page) {
  await page.keyboard.press('Control+k');
  await page.keyboard.type('Quota');
  await expect(finder(page).getByRole('option', { name: 'Quota', exact: true })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(finder(page)).toHaveCount(0);
  await expect(panel(page)).toBeVisible();
}

/** Nothing is drawn over any part of the panel, and all of it is in the window. */
async function expectOnTop(page: Page) {
  // It moves a little as it appears.
  await panel(page).evaluate((node) =>
    Promise.all(node.getAnimations().map((animation) => animation.finished)),
  );
  const covered = await panel(page).evaluate((node) => {
    const { left, right, top, bottom } = node.getBoundingClientRect();
    const found: string[] = [];
    for (let x = left + 14; x < right - 13; x += 20) {
      for (let y = top + 14; y < bottom - 13; y += 10) {
        const at = document.elementFromPoint(x, y);
        if (!at || !node.contains(at)) found.push(`${x},${y}: ${at?.className}`);
      }
    }
    return found;
  });
  expect(covered).toEqual([]);
}

/** The core's roster with another quota in it. */
async function withQuota(page: Page, bridge: string, quota: QuotaBlock[]) {
  await page.routeWebSocket(bridge, (socket) => {
    const core = socket.connectToServer();
    core.onMessage((message) => {
      const push = JSON.parse(String(message));
      if (push.event === 'roster') push.payload.quota = quota;
      socket.send(JSON.stringify(push));
    });
  });
}

const live = (name: string, used: number): QuotaBlock => ({
  id: name,
  name,
  account: null,
  state: { type: 'live' },
  note: null,
  noteUntilMs: null,
  used,
  limits: [{ name: 'Week', used, strokes: 10, low: false, out: false, resetsMs: null }],
});

async function open(page: Page, site: string, core: string) {
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await expect(botRow(page, 'Orbit')).toBeVisible();
}

test('the meter has a bar for each login, and says what is used', async ({ app }) => {
  await expect(meter(app)).toHaveAccessibleName(
    'Quota. Claude 62 % used, Codex Work 100 % used, Codex Home 48 % used, Gemini 84 % used, ' +
      'Mistral no reading, OpenCode Go no reading, Kimi no reading',
  );
  // Six at most: four with a reading and two dots.
  await expect(bars(app)).toHaveCount(6);
  await expect(meter(app).locator('g')).toHaveCount(4);
  const heights = await meter(app)
    .locator('[data-used]')
    .evaluateAll((all) => all.map((bar) => Number(bar.getAttribute('height'))));
  expect(heights[0]).toBeCloseTo(0.62 * 16);
  expect(heights[1]).toBe(16);
  expect(heights[3]).toBeCloseTo(0.84 * 16);
});

test('the tally opens on hover, and stays after a press until Esc', async ({ app }) => {
  await meter(app).hover();
  await expect(panel(app)).toBeVisible();
  await expectOnTop(app);
  // The pointer can go into it, and it goes when the pointer leaves.
  await block(app, 'Claude').hover();
  await app.waitForTimeout(400);
  await expect(panel(app)).toBeVisible();
  await app.mouse.move(1000, 300);
  await expect(panel(app)).toHaveCount(0);

  await meter(app).click();
  await app.mouse.move(1000, 300);
  await app.waitForTimeout(400);
  await expect(panel(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(panel(app)).toHaveCount(0);

  await meter(app).click();
  await app.mouse.click(1000, 300);
  await expect(panel(app)).toHaveCount(0);
});

test('the keys open the tally, and Esc gives the focus back', async ({ app }) => {
  await meter(app).focus();
  await app.keyboard.press('Enter');
  await expect(panel(app)).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(panel(app)).toHaveCount(0);
  await expect(meter(app)).toBeFocused();
});

test('one panel of the rail is open at a time', async ({ app }) => {
  await app.getByRole('button', { name: 'Pinned', exact: true }).click();
  await expect(app.getByRole('dialog', { name: 'Pinned' })).toBeVisible();
  await meter(app).click();
  await expect(app.getByRole('dialog', { name: 'Pinned' })).toHaveCount(0);
  await expect(panel(app)).toBeVisible();
});

test('the tally shows every state of a provider', async ({ app }) => {
  await meter(app).click();
  const rows = (name: string) => block(app, name).getByRole('img');
  const time = String.raw`(\w{3} )?\d\d:\d\d`;

  await expect(rows('Claude')).toHaveCount(3);
  await expect(rows('Claude').nth(0)).toHaveAccessibleName(
    new RegExp(`^Session: 37 % used, resets ${time}$`),
  );
  await expect(rows('Claude').nth(1)).toHaveAccessibleName(
    /^Week: 62 % used, resets \w{3} \d\d:\d\d$/,
  );
  await expect(rows('Claude').nth(0).locator('[data-on]')).toHaveCount(7);
  await expect(rows('Claude').nth(2)).toHaveAttribute('data-low');

  await expect(rows('Codex, Work').nth(0)).toHaveAttribute('data-out');
  await expect(rows('Codex, Work').nth(0).locator('[data-on]')).toHaveCount(20);
  await expect(rows('Codex, Home').nth(0)).toHaveAccessibleName('Session: 0 % used');
  // Far away: the date.
  await expect(rows('Codex, Home').nth(1)).toHaveAccessibleName(
    /^Month: 48 % used, resets \d{1,2} \w{3}$/,
  );

  await expect(block(app, 'Gemini')).toContainText(/read at \d\d:\d\d/);
  await expect(rows('Gemini')).toHaveCount(1);
  await expect(block(app, 'Mistral')).toContainText(new RegExp(`Limited until ${time}`));
  await expect(block(app, 'OpenCode Go')).toContainText('No reading');
  await expect(block(app, 'Kimi')).toContainText('Reading…');
});

test('the tally opens beside the list of bots, and at the left of a sidebar at the right', async ({
  app,
}) => {
  await asList(app);
  await expect.poll(async () => (await box(bots(app))).width).toBe(272);
  await meter(app).click();
  await expectOnTop(app);
  expect((await box(panel(app))).x).toBe(272 + 12);
  await app.keyboard.press('Control+b');
  await expect(panel(app)).toHaveCount(0);
  await expect.poll(async () => (await box(bots(app))).width).toBe(80);

  await app.keyboard.press('Control+k');
  await app.keyboard.type('Move the sidebar to the right');
  await app.keyboard.press('Enter');
  await expect.poll(async () => (await box(bots(app))).x).toBe(1440 - 80);
  await meter(app).hover();
  await expectOnTop(app);
  const { x, width } = await box(panel(app));
  expect(x + width).toBe(1440 - 80 - 12);
});

test('the finder opens the tally, in the rail and in the list', async ({ app }) => {
  await fromFinder(app);
  await expectOnTop(app);
  await app.keyboard.press('Escape');
  await expect(panel(app)).toHaveCount(0);
  await asList(app);
  await fromFinder(app);
  await expect(block(app, 'Claude')).toBeVisible();
});

test('without a provider there is no meter, and the finder says that there is no reading', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await withQuota(page, core, []);
  await open(page, site, core);
  await expect(meter(page)).toHaveCount(0);
  await fromFinder(page);
  await expect(panel(page)).toContainText('No reading yet.');
  await page.keyboard.press('Escape');
  await expect(panel(page)).toHaveCount(0);
});

test('a tall tally scrolls under its heading', async ({ page, site, core, problems }) => {
  void problems;
  await page.setViewportSize({ width: 900, height: 600 });
  await withQuota(page, core, Array.from({ length: 14 }, (_, i) => live(`Provider ${i + 1}`, 50)));
  await open(page, site, core);
  await meter(page).click();
  await expectOnTop(page);
  const { y, height } = await box(panel(page));
  expect([y, y + height]).toEqual([8, 592]);

  const heading = panel(page).getByText('resets', { exact: true });
  const before = await box(heading);
  await block(page, 'Provider 14').scrollIntoViewIfNeeded();
  await expect(block(page, 'Provider 1')).not.toBeInViewport();
  await expect(block(page, 'Provider 14')).toBeInViewport({ ratio: 1 });
  expect(await box(heading)).toEqual(before);
});

/** The meter and the mark are whole in the window, and nothing is over them. */
async function expectFoot(page: Page) {
  const mark = bots(page).getByRole('button', { name: 'Ortzi' });
  for (const at of [meter(page), mark]) {
    await expect(at).toBeInViewport({ ratio: 1 });
    await at.click({ trial: true });
  }
}

test('the foot stays in sight over a long list, also with the line of an update', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await page.setViewportSize({ width: 900, height: 600 });
  const offer = { version: '0.4.0', releases: [] };
  await installTauri(page, {
    bridge: core,
    token: 'any',
    keychain: true,
    release: { version: '0.2.0', offer },
  });
  await page.goto(site);
  await page.getByRole('button', { name: 'Try the demo', exact: true }).click();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await expect(bots(page).getByRole('button', { name: /^Update available/ })).toBeInViewport();
  const scrolls = () => bots(page).evaluate((node) => node.scrollHeight > node.clientHeight + 40);
  await expectFoot(page);
  expect(await scrolls()).toBe(true);
  await asList(page);
  await expect.poll(async () => (await box(bots(page))).width).toBe(272);
  await expectFoot(page);
  expect(await scrolls()).toBe(true);
});

test('the times stay right while the tally is open', async ({ page, site, core, problems }) => {
  void problems;
  const at = new Date(2027, 0, 5, 23, 50).getTime();
  await page.clock.install({ time: at });
  const early = new Date(2027, 0, 6, 1, 30).getTime();
  const one = live('Aster', 50);
  one.limits[0]!.resetsMs = early;
  await withQuota(page, core, [one]);
  await open(page, site, core);
  await meter(page).click();
  await expect(block(page, 'Aster').getByRole('img')).toHaveAccessibleName(/resets Wed 01:30$/);
  await page.clock.runFor(15 * 60_000);
  await expect(block(page, 'Aster').getByRole('img')).toHaveAccessibleName(/resets 01:30$/);
  await expect(block(page, 'Aster').locator('time')).toHaveText('01:30');
});
