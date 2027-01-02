// The pictures and the files of a bot, where the bot put them: seen large, opened and saved. The
// fixture has them all in one chat, and the bridge stands in for what the desktop app does.
import type { Locator, Page } from '@playwright/test';
import type { FileRef, Item, Part } from '../src/core/types';
import { botRow, expect, test as base } from './harness';
import { box, main, replies, reply, scroller, staged, toEnd } from './staged';
import { installTauri } from './tauriFake';

/** What the page asked of the shell about files, and what it asked the web for. */
const test = base.extend<{ asked: { method: string; params: unknown }[]; web: string[] }>({
  asked: async ({}, use) => use([]),
  web: async ({}, use) => use([]),
  page: async ({ page, core, asked, web }, use) => {
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      socket.onMessage((message) => {
        const { method, params } = JSON.parse(String(message)) as (typeof asked)[number];
        // A video that plays asks for its file by itself: see media.spec.ts.
        if (/^(open|save|stop)File$|^showPicture$/.test(method)) asked.push({ method, params });
        server.send(message);
      });
    });
    page.on('request', (request) => {
      if (!/^(http:\/\/127\.0\.0\.1:|data:)/.test(request.url())) web.push(request.url());
    });
    await use(page);
  },
});

const CHAT = 's_mer366';
const SAVED = 'Saved to Downloads';

const button = (app: Page, name: string | RegExp) =>
  main(app).getByRole('button', { name, exact: typeof name === 'string' });
const picture = (app: Page, name: string) => button(app, `Open ${name}`);
/** The chip of a file, by the name in it. */
const chip = (app: Page, name: string) => main(app).locator('.bf', { hasText: name });
const viewer = (app: Page) => app.locator('dialog.vw');
const large = (app: Page) => viewer(app).locator('.vw-p');

async function openFiled(app: Page) {
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-366/ })
    .click();
  await expect(main(app).getByRole('heading', { level: 1 })).toContainText('MER-366');
  await expect(picture(app, 'board-phone.png').locator('img')).toBeVisible();
}

test('a reply shows its words, pictures and files in the order in which the bot put them', async ({
  app,
  web,
}) => {
  await openFiled(app);
  const said = main(app).locator('.row.bot', { hasText: 'On Mondays' }).locator('.parts');
  const order = await said.locator('> *').evaluateAll((parts) =>
    parts.map((part) => part.querySelector('button')?.getAttribute('aria-label') ?? part.textContent),
  );
  expect(order).toEqual([
    expect.stringContaining('On Mondays there are four times as many'),
    'Open reorders-per-day.png',
    expect.stringContaining('Each reorder locks the whole column'),
    expect.stringMatching(/^Open monday-load\.pdf, \d+ B$/),
    expect.stringMatching(/^Open reorders\.csv, \d+ KB$/),
  ]);

  // Pictures that follow each other share a line.
  const three = await Promise.all(
    ['before', 'after', 'phone'].map((name) => box(picture(app, `board-${name}.png`))),
  );
  expect(new Set(three.map(({ y }) => y)).size).toBe(1);
  expect(three.map(({ height }) => height)).toEqual([150, 150, 150]);

  await expect(scroller(app)).not.toContainText(/MEDIA:|\/srv\//);
  expect(web).toEqual([]);
});

test('the viewer moves with the arrows, keeps the focus and gives it back', async ({ app }) => {
  await openFiled(app);
  await picture(app, 'board-before.png').click();
  await expect(viewer(app)).toBeVisible();
  await expect(viewer(app)).toContainText(/board-before\.png\d+ KB · 1 of 3/);
  await expect(viewer(app).getByRole('button', { name: 'Previous picture' })).toHaveCount(0);

  await app.keyboard.press('ArrowRight');
  await expect(viewer(app)).toContainText(/board-after\.png.*2 of 3/);
  await viewer(app).getByRole('button', { name: 'Next picture' }).click();
  await expect(viewer(app)).toContainText(/board-phone\.png.*3 of 3/);
  await expect(viewer(app).getByRole('button', { name: 'Next picture' })).toHaveCount(0);
  await app.keyboard.press('ArrowRight');
  await expect(viewer(app)).toContainText('3 of 3');
  await app.keyboard.press('ArrowLeft');
  await expect(viewer(app)).toContainText('2 of 3');

  const inside = () => viewer(app).evaluate((node) => node.contains(document.activeElement));
  const stops = new Set<string | null>();
  for (let i = 0; i < 7; i++) {
    await app.keyboard.press(i < 5 ? 'Tab' : 'Shift+Tab');
    expect(await inside()).toBe(true);
    stops.add(await app.evaluate(() => document.activeElement!.className));
  }
  expect(stops.size).toBeGreaterThan(2);

  await app.keyboard.press('Escape');
  await expect(viewer(app)).toHaveCount(0);
  await expect(picture(app, 'board-before.png')).toBeFocused();
});

test('a press on the picture switches between all of it and large', async ({ app }) => {
  // Nothing of it is measured on its way in.
  await app.emulateMedia({ reducedMotion: 'reduce' });
  await openFiled(app);
  await picture(app, 'board-phone.png').click();
  const view = viewer(app).locator('.vw-s');
  const whole = await box(large(app));
  const room = await box(view);
  expect(whole.y).toBeGreaterThanOrEqual(room.y);
  expect(whole.y + whole.height).toBeLessThanOrEqual(room.y + room.height);

  // The point that he presses comes to the middle.
  await large(app).click({ position: { x: whole.width / 2, y: whole.height * 0.6 } });
  await expect(large(app)).toHaveAttribute('aria-pressed', 'true');
  const big = await box(large(app));
  expect(big.width).toBeGreaterThan(whole.width * 1.4);
  expect(Math.abs(big.y + big.height * 0.6 - (room.y + room.height / 2))).toBeLessThan(2);

  await large(app).click();
  await expect(large(app)).toHaveAttribute('aria-pressed', 'false');
  expect((await box(large(app))).width).toBe(whole.width);
  await app.mouse.click(room.x + 20, room.y + 20);
  await expect(viewer(app)).toHaveCount(0);
});

test('Esc closes the viewer before it stops a turn', async ({ app }) => {
  await openFiled(app);
  await main(app).getByRole('textbox', { name: 'Message' }).fill('Go on, please.');
  await app.keyboard.press('Enter');
  const stop = main(app).getByRole('button', { name: 'Stop', exact: true });
  await expect(stop).toBeVisible();
  await picture(app, 'board-before.png').click();
  await expect(viewer(app)).toBeVisible();

  await app.keyboard.press('Escape');
  await expect(viewer(app)).toHaveCount(0);
  await expect(stop).toBeVisible();
  await expect(main(app).getByText('Interrupted')).toHaveCount(0);
});

test('a file opens in the app of the system, and its icon saves it', async ({ app, asked }) => {
  await openFiled(app);
  const csv = chip(app, 'reorders.csv');
  await csv.getByRole('button', { name: /^Open/ }).click();
  await expect(csv.getByRole('button', { name: /^Stop/ })).toBeVisible();
  await expect(csv.getByRole('button', { name: /^Open/ })).toBeVisible();

  await csv.getByRole('button', { name: /^Save/ }).click();
  await expect(csv.locator('small')).toHaveText(SAVED);
  await expect(csv.locator('small')).toHaveText(/KB$/);

  // The page names the message and the file, never a path.
  const of = { conversationId: CHAT, itemId: expect.any(String), fileId: expect.any(String) };
  expect(asked).toEqual([
    { method: 'openFile', params: of },
    { method: 'saveFile', params: of },
  ]);
  expect(JSON.stringify(asked)).not.toMatch(/csv|srv/);
});

test('a file that is on its way is stopped by a press', async ({ app, asked }) => {
  await openFiled(app);
  const csv = chip(app, 'reorders.csv');
  await csv.getByRole('button', { name: /^Save/ }).click();
  await csv.getByRole('button', { name: /^Stop/ }).click();
  await expect(csv.locator('small')).toHaveText(/KB$/);
  await expect.poll(() => asked.map((call) => call.method)).toEqual(['saveFile', 'stopFile']);
  // Nothing more is said of it, also once the download has ended.
  await app.waitForTimeout(600);
  await expect(csv.locator('small')).toHaveText(/KB$/);
});

test('a file that failed says why, and a press tries again', async ({ app }) => {
  await openFiled(app);
  const april = chip(app, 'orders-april.csv');
  await april.scrollIntoViewIfNeeded();
  await april.getByRole('button', { name: /^Save/ }).click();
  await expect(april.locator('small')).toHaveText('The connection broke off');

  // It does what failed: it saves, and does not open.
  await april.getByRole('button', { name: /^Open/ }).click();
  await expect(april.locator('small')).toHaveText(SAVED);
});

test('a file that is gone says so and takes no press, and a program is only saved', async ({
  app,
  asked,
}) => {
  await openFiled(app);
  const may = chip(app, 'orders-may.csv');
  await may.scrollIntoViewIfNeeded();
  await expect(may).toContainText('No longer on the gateway');
  await expect(may.getByRole('button')).toHaveCount(0);

  const script = chip(app, 'clean-exports.sh');
  await expect(script.getByRole('button')).toHaveCount(1);
  await script.getByRole('button', { name: /^Save/ }).click();
  await expect(script.locator('small')).toHaveText(SAVED);
  expect(asked.map((call) => call.method)).toEqual(['saveFile']);
});

test('a picture of the web is asked for when he wants it, and not by the page', async ({
  app,
  asked,
  web,
}) => {
  await openFiled(app);
  const uptime = button(app, 'Picture from status.example.com Show');
  await expect(uptime).toBeVisible();
  expect(asked).toEqual([]);

  await uptime.click();
  await expect(picture(app, 'uptime.png').locator('img')).toBeVisible();
  expect(asked.map((call) => call.method)).toEqual(['showPicture']);
  expect(web).toEqual([]);
  // It is a picture as the others: it is one of four now.
  await picture(app, 'uptime.png').click();
  await expect(viewer(app)).toContainText('4 of 4');
});

test('his own picture opens large, and his own file is opened and saved', async ({ app }) => {
  await openFiled(app);
  const mine = main(app).getByRole('button', { name: 'Open Screenshot 09.41.png' });
  await mine.scrollIntoViewIfNeeded();
  await mine.click();
  await expect(viewer(app)).toContainText('Screenshot 09.41.png');
  await expect(viewer(app)).not.toContainText(' of ');
  await viewer(app).getByRole('button', { name: 'Save' }).click();
  await expect(viewer(app).getByRole('button', { name: SAVED })).toBeVisible();
  await viewer(app).getByRole('button', { name: 'Close' }).click();
  await expect(mine).toBeFocused();

  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /UI stack research/ })
    .click();
  const requirements = chip(app, 'requirements.md');
  await expect(requirements).toContainText('3 KB');
  await requirements.getByRole('button', { name: /^Save/ }).click();
  await expect(requirements.locator('small')).toHaveText(SAVED);
});

test('at the smallest window nothing is cut off', async ({ app }) => {
  await app.setViewportSize({ width: 900, height: 600 });
  await openFiled(app);
  const wide = () => scroller(app).evaluate((node) => node.scrollWidth - node.clientWidth);
  expect(await wide()).toBe(0);
  await chip(app, 'orders-may.csv').scrollIntoViewIfNeeded();
  expect(await wide()).toBe(0);

  await picture(app, 'board-before.png').click();
  const view = await box(viewer(app));
  expect(view).toMatchObject({ x: 0, y: 0, width: 900, height: 600 });
  for (const part of [large(app), viewer(app).getByRole('button', { name: 'Close' })]) {
    const { x, y, width, height } = await box(part);
    expect(x).toBeGreaterThanOrEqual(0);
    expect(x + width).toBeLessThanOrEqual(900);
    expect(y + height).toBeLessThanOrEqual(600);
  }
});

test('on the Mac the viewer leaves the window buttons their room, and its top drags', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await page.addInitScript(() =>
    Object.defineProperty(navigator, 'platform', { get: () => 'MacIntel' }),
  );
  await installTauri(page, { bridge: core, token: 'any', keychain: true });
  await page.goto(site);
  await page.getByRole('button', { name: 'Try the demo' }).click();
  await openFiled(page);
  // The commands of the app, and not those of the bridge.
  const report = chip(page, 'monday-load.pdf');
  await report.getByRole('button', { name: /^Save/ }).click();
  await expect(report.locator('small')).toHaveText(SAVED);

  await picture(page, 'board-before.png').click();
  const top = viewer(page).locator('header');
  await expect(top).toHaveAttribute('data-tauri-drag-region', 'deep');
  // The last of the three buttons ends at 67.
  expect((await box(viewer(page).getByText('board-before.png'))).x).toBeGreaterThan(80);
  await page.evaluate('window.setFullScreen(true)');
  await expect.poll(async () => (await box(viewer(page).getByText('board-before.png'))).x).toBe(20);
});

const TEXT = Array.from({ length: 14 }, (_, i) => `Paragraph ${i} of what follows.`).join('\n\n');

const shot = (image: FileRef['image']): FileRef => ({
  id: 'f1',
  name: 'shot.png',
  mimeType: 'image/png',
  kind: 'image',
  sizeBytes: null,
  image,
  opens: true,
  gone: null,
});

/** A long reply with a picture between its first words and the rest of them. */
function pictured(image: FileRef['image']): Item {
  const parts: Part[] = [
    { type: 'markdown', text: TEXT },
    { type: 'pictures', pictures: [shot(image)] },
    { type: 'markdown', text: TEXT.replaceAll('Paragraph', 'Later') },
  ];
  const item = reply('pictured', TEXT);
  return { ...item, body: { ...item.body, parts } as Item['body'] };
}

test.describe('a picture that comes late', () => {
  const TALL = { id: 'p1', width: 300, height: 1200 };

  /** What is on screen does not move when the picture gets its size. */
  async function staysStill(page: Page, at: Locator, send: () => void) {
    await page.waitForTimeout(300);
    const before = await box(at);
    const place = main(page).locator('.pic');
    const was = (await place.evaluate((node) => node.clientHeight))!;
    send();
    await expect.poll(() => place.evaluate((node) => node.clientHeight)).not.toBe(was);
    await page.waitForTimeout(100);
    expect(Math.abs((await box(at)).y - before.y)).toBeLessThan(1);
  }

  test('moves nothing at the end of the chat', async ({ page, site, core }) => {
    const items = [pictured(null), ...replies('after', 2)];
    const send = await staged(page, site, core, items);
    await staysStill(page, main(page).getByText('Short after 1.'), () => send(pictured(TALL)));
    expect(await toEnd(page)).toBeLessThan(2);
  });

  test('does not move the words under it that he reads', async ({ page, site, core }) => {
    const items = [...replies('first', 3), pictured(null), ...replies('after', 30)];
    const send = await staged(page, site, core, items);
    const words = main(page).getByText('Later 9 of what follows.');
    await scrollTo(page, words);
    await staysStill(page, words, () => send(pictured(TALL)));
  });

  test('does not move the words over it that he reads', async ({ page, site, core }) => {
    const items = [...replies('first', 3), pictured(null), ...replies('after', 30)];
    const send = await staged(page, site, core, items);
    const words = main(page).getByText('Paragraph 9 of what follows.');
    await scrollTo(page, words);
    await staysStill(page, words, () => send(pictured(TALL)));
  });
});

test('a very high or wide picture keeps a place that can be seen whole', async ({
  page,
  site,
  core,
}) => {
  const place = main(page).locator('.pic');
  const send = await staged(page, site, core, [pictured({ id: 'p1', width: 40, height: 4000 })]);
  await expect.poll(async () => (await box(place)).height).toBe(360);
  send(pictured({ id: 'p1', width: 4000, height: 10 }));
  await expect.poll(async () => (await box(place)).height).toBe(40);
});

/** Turns the wheel up, as he does, until the words are near the top of the view. */
async function scrollTo(page: Page, words: Locator) {
  const view = await box(scroller(page));
  await page.mouse.move(view.x + view.width / 2, view.y + view.height / 2);
  for (let i = 0; i < 60; i++) {
    // Not `box`: a row that goes out of sight meanwhile is not there any more.
    const tops = await words.evaluateAll((all) => all.map((one) => one.getBoundingClientRect().top));
    const y = tops.length ? tops[0]! - view.y : -1;
    if (y >= 40 && y < 340) return;
    await page.mouse.wheel(0, y >= 340 ? 200 : -200);
    await page.waitForTimeout(30);
  }
  throw new Error('The words did not come into view');
}
