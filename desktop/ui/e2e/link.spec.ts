// What the UI says when the core is away from its gateway, or refuses an intent. The fixture core
// is always online and refuses little, so the test stands between it and the page.
import type { Locator, Page } from '@playwright/test';
import type { Connection, Push, Roster } from '../src/core/types';
import { botRow, bots, expect, runningReplyIn, test as base } from './harness';
import { installTauri } from './tauriFake';

const REASON = 'Not built yet';
const RETURNING: Connection = { state: 'returning', message: null, retry: null };
const REASONED = 'The gateway cannot be reached';
/** Offline where a press can help, and the same connection after the press. */
const OFFERED: Connection = { state: 'offline', message: REASONED, retry: 'offered' };
const TRYING: Connection = { state: 'returning', message: null, retry: 'trying' };

interface Link {
  /** How often the page called this method. */
  calls(method: string): number;
  /** What the roster says about the gateway from now on. `null` is online. */
  connection(next: Connection | null, roster?: Partial<Roster>): void;
  /** Calls of this method are held until `answer`, then refused. */
  refuse(method: string): void;
  answer(): Promise<void>;
}

const test = base.extend<{ link: Link; inApp: boolean; onMac: boolean }>({
  /** In the app and not in a browser: then the Ortzi mark stands in the column of bots. */
  inApp: [false, { option: true }],
  /** The app on the Mac: the window buttons sit over the page. */
  onMac: [false, { option: true }],
  link: async ({ page, site, core, problems, inApp, onMac }, use) => {
    void problems;
    const calls: string[] = [];
    const refused = new Set<string>();
    const held: (() => void)[] = [];
    let connection: Connection | null = null;
    let changes: Partial<Roster> = {};
    let roster: Roster | null = null;
    let push: (roster: Roster) => void = () => {};

    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      push = (next) =>
        socket.send(
          JSON.stringify({ event: 'roster', payload: { ...next, ...changes, connection } }),
        );
      server.onMessage((message) => {
        const sent = JSON.parse(String(message)) as Push;
        if (!('event' in sent) || sent.event !== 'roster') return socket.send(message);
        roster = sent.payload;
        push(roster);
      });
      socket.onMessage((message) => {
        const call = JSON.parse(String(message)) as { id: number; method: string };
        calls.push(call.method);
        if (!refused.has(call.method)) return server.send(message);
        const error = { type: 'refused', reason: REASON };
        held.push(() => socket.send(JSON.stringify({ id: call.id, error })));
      });
    });
    if (onMac) {
      await page.addInitScript(() =>
        Object.defineProperty(navigator, 'platform', { get: () => 'MacIntel' }),
      );
    }
    if (inApp) {
      await installTauri(page, { bridge: core, token: 'any', keychain: true });
      await page.goto(site);
      await page.getByRole('button', { name: 'Try the demo' }).click();
    } else {
      await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    }
    await expect(botRow(page, 'Orbit')).toBeVisible();

    await use({
      calls: (method) => calls.filter((call) => call === method).length,
      connection(next, roster_) {
        connection = next;
        changes = roster_ ?? {};
        push(roster!);
      },
      refuse: (method) => void refused.add(method),
      // The page sends its call in its own time: wait for it before refusing it.
      async answer() {
        await expect.poll(() => held.length).toBeGreaterThan(0);
        held.splice(0).forEach((send) => send());
      },
    });
  },
});

const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const line = (page: Page) => page.getByRole('status', { name: 'Connection' });
const toast = (page: Page) => page.locator('.toast');
const sign = (at: Page | Locator) => at.getByRole('status', { name: 'Connecting' });
const mark = (page: Page) => bots(page).getByRole('button', { name: 'Ortzi' });
const title = (page: Page) => main(page).getByRole('heading', { level: 1 });
const box = async (at: Locator) => (await at.boundingBox())!;

async function openRunning(page: Page) {
  await botRow(page, 'Orbit').click();
  await page
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-378/ })
    .click();
  await expect(page.getByRole('group', { name: 'Queued messages' })).toBeVisible();
  await runningReplyIn(page);
}

test('a line on the chat says that the gateway is away, and the bots stay', async ({
  page,
  link,
}) => {
  await expect(line(page)).toBeHidden();
  link.connection({ state: 'connecting', message: null, retry: null });
  await expect(line(page)).toHaveText('Connecting…');
  link.connection({ state: 'offline', message: REASONED, retry: null });
  await expect(line(page)).toHaveText('Offline · The gateway cannot be reached');
  await expect(botRow(page, 'Orbit')).toBeVisible();
  const chat = (await main(page).boundingBox())!;
  const strip = (await line(page).boundingBox())!;
  expect([strip.x, strip.y, strip.width]).toEqual([chat.x, 0, chat.width]);
  link.connection(null);
  await expect(line(page)).toBeHidden();
});

test('for the first moments after a loss a small sign shows, and nothing moves for it', async ({
  page,
  link,
}) => {
  await page.setViewportSize({ width: 900, height: 700 });
  await openRunning(page);
  await title(page).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Rename' }).click();
  const long = 'Filters of the Meridian list that stay when he comes back to it from a detail';
  await page.keyboard.press('Control+a');
  await page.keyboard.type(long);
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText(long);
  const places = () => Promise.all([title(page), field(page), main(page).locator('.status')].map(box));
  const before = await places();

  link.connection(RETURNING);
  await expect(sign(main(page))).toBeVisible();
  await expect(sign(main(page))).toHaveText('Connecting…');
  await expect(line(page)).toBeHidden();
  expect(await places()).toEqual(before);

  link.connection({ state: 'offline', message: REASONED, retry: null });
  await expect(line(page)).toBeVisible();
  await expect(sign(page)).toBeHidden();
  link.connection(RETURNING);
  await expect(line(page)).toBeHidden();
  link.connection(null);
  await expect(sign(page)).toBeHidden();
});

test('a new session shows the sign as well', async ({ page, link }) => {
  await botRow(page, 'Orbit').click();
  await expect(title(page)).toHaveText('Orbit');
  await page.keyboard.press('Control+n');
  await expect(title(page)).toHaveText('New session');
  link.connection(RETURNING);
  await expect(sign(main(page))).toBeVisible();
});

test.describe('in the app', () => {
  test.use({ inApp: true });

  test('the sign stands beside the Ortzi mark, or in the chat when that is out of sight', async ({
    page,
    link,
  }) => {
    await botRow(page, 'Orbit').click();
    await expect(title(page)).toHaveText('Orbit');
    const before = await box(mark(page));

    link.connection(RETURNING);
    await expect(sign(bots(page))).toBeVisible();
    await expect(sign(main(page))).toHaveCount(0);
    expect(await box(mark(page))).toEqual(before);
    const ring = await box(sign(bots(page)));
    const column = await box(bots(page));
    expect(ring.x + ring.width).toBeLessThan(column.x + column.width);

    // With the quota over it the mark stays in sight in a low window. Without, it scrolls away.
    await page.setViewportSize({ width: 1200, height: 420 });
    await expect(mark(page)).toBeInViewport({ ratio: 1 });
    await expect(sign(main(page))).toHaveCount(0);
    link.connection(RETURNING, { quota: [] });
    await expect(sign(main(page))).toBeVisible();
  });

  test('the core is woken when he comes back and when the network does', async ({ page, link }) => {
    await wakes(page, link);
  });
});

test.describe('in the app on the Mac', () => {
  test.use({ inApp: true, onMac: true });

  test('with the sidebar at the right the strip comes under the chat header', async ({
    page,
    link,
  }) => {
    await botRow(page, 'Orbit').click();
    await expect(title(page)).toHaveText('Orbit');
    const header = main(page).locator('header.chead');
    link.connection({ state: 'offline', message: REASONED, retry: null });
    await expect(line(page)).toBeVisible();
    // At the left the strip is on top, as ever.
    expect((await box(line(page))).y).toBe(0);

    await page.keyboard.press('Control+k');
    await page.keyboard.type('Move the sidebar to the right');
    await page.keyboard.press('Enter');
    // Not behind the window buttons, which stay over the header.
    await expect.poll(async () => (await box(header)).y).toBe(0);
    const [head, strip] = [await box(header), await box(line(page))];
    expect([strip.y, strip.x, strip.width]).toEqual([head.height, head.x, head.width]);
  });
});

async function wakes(page: Page, link: Link) {
  for (const event of ['focus', 'online']) {
    const before = link.calls('wake');
    await page.evaluate((name) => window.dispatchEvent(new Event(name)), event);
    await expect.poll(() => link.calls('wake')).toBe(before + 1);
  }
}

test('the core is woken from a browser too', async ({ page, link }) => {
  await wakes(page, link);
});

/** As the window tells it: minimized or hidden is out of sight, another app in front is not. */
async function visibility(page: Page, state: DocumentVisibilityState) {
  await page.evaluate((next) => {
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => next });
    document.dispatchEvent(new Event('visibilitychange'));
  }, state);
}

test('the core is paused while the window is hidden, and not when it only loses focus', async ({
  page,
  link,
}) => {
  // A page says at its start that it is in sight, also one that was loaded again.
  await expect.poll(() => link.calls('resume')).toBe(1);
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await visibility(page, 'hidden');
  await expect.poll(() => link.calls('pause')).toBe(1);
  expect(link.calls('resume')).toBe(1);
  await visibility(page, 'visible');
  await expect.poll(() => link.calls('resume')).toBe(2);
  expect(link.calls('pause')).toBe(1);
});

test('older rows that a loss took with it are asked for again', async ({ page, link }) => {
  link.refuse('loadOlder');
  await botRow(page, 'Sentinel').click();
  await page
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /Home server migration log/ })
    .click();
  await expect(title(page)).toHaveText(/Home server migration log/);
  await main(page)
    .locator('.scroll')
    .evaluate((node) => node.scrollTo(0, 0));
  await expect.poll(() => link.calls('loadOlder')).toBe(1);
  link.connection(RETURNING);
  link.connection(null);
  await expect.poll(() => link.calls('loadOlder')).toBe(2);
  // And they are asked for in those moments when he scrolls: the core keeps the question.
  link.connection(RETURNING);
  await main(page)
    .locator('.scroll')
    .evaluate((node) => node.scrollBy(0, 40));
  await expect.poll(() => link.calls('loadOlder')).toBe(3);
});

test('the line also shows before there is a bot to show', async ({ page, site, core }) => {
  await page.routeWebSocket(core, (socket) => {
    const roster: Roster = {
      revision: 1,
      needsYou: [],
      pinned: [],
      bots: [],
      connection: OFFERED,
    };
    // As the core does: the press is said in the next roster.
    socket.onMessage((message) => {
      const { method } = JSON.parse(String(message)) as { method: string };
      if (method !== 'retryConnection') return;
      const payload = { ...roster, revision: 2, connection: TRYING };
      socket.send(JSON.stringify({ event: 'roster', payload }));
    });
    socket.send(JSON.stringify({ event: 'roster', payload: roster }));
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await expect(line(page)).toHaveText(`Offline · ${REASONED}Retry`);
  await retry(page).click();
  await expect(line(page)).toHaveText('Connecting…');
});

const retry = (page: Page) => line(page).getByRole('button', { name: 'Retry' });

test('offline, the strip has a Retry button that tries, and says so in the same height', async ({
  page,
  link,
}) => {
  await openRunning(page);
  link.connection(OFFERED);
  await expect(line(page)).toHaveText(`Offline · ${REASONED}Retry`);
  const strip = await box(line(page));
  const button = await box(retry(page));
  expect(strip.height).toBe(28);
  expect(button.height).toBe(22);
  expect(button.y).toBeGreaterThan(strip.y);
  await retry(page).click();
  await expect.poll(() => link.calls('retryConnection')).toBe(1);

  link.connection(TRYING);
  await expect(line(page)).toHaveText('Connecting…');
  await expect(retry(page)).toHaveCount(0);
  await expect(line(page).locator('.ring')).toHaveCSS('animation-play-state', 'running');
  expect(await box(line(page))).toEqual(strip);
  // The strip says it: the small sign of a loss would say it twice.
  await expect(sign(page)).toBeHidden();

  link.connection(OFFERED);
  await expect(retry(page)).toBeVisible();
});

test('the button is there in a new session too, and not where a press cannot help', async ({
  page,
  link,
}) => {
  await botRow(page, 'Orbit').click();
  await expect(title(page)).toHaveText('Orbit');
  await page.keyboard.press('Control+n');
  await expect(title(page)).toHaveText('New session');
  link.connection(OFFERED);
  await retry(page).press('Enter');
  await expect.poll(() => link.calls('retryConnection')).toBe(1);
  link.connection({ state: 'offline', message: 'The gateway did not accept them', retry: null });
  await expect(line(page)).toHaveText('Offline · The gateway did not accept them');
  await expect(retry(page)).toHaveCount(0);
});

test('a refused steer shows why, and keeps his text and what he typed since', async ({
  page,
  link,
}) => {
  await openRunning(page);
  link.refuse('send');
  await field(page).fill('Name the flag mer_filters.');
  await field(page).press('Enter');
  await expect(field(page)).toHaveValue('');
  await field(page).pressSequentially('And tell me why.');
  await link.answer();
  await expect(toast(page)).toHaveText(REASON);
  await expect(field(page)).toHaveValue('Name the flag mer_filters.\nAnd tell me why.');
});

test('a refused Stop shows why', async ({ page, link }) => {
  await openRunning(page);
  link.refuse('stop');
  await main(page).getByRole('button', { name: 'Stop', exact: true }).click();
  await link.answer();
  await expect(toast(page)).toHaveText(REASON);
});

test('a refused new session keeps his first message', async ({ page, link }) => {
  await botRow(page, 'Orbit').click();
  await expect(main(page).getByRole('heading', { level: 1 })).toHaveText('Orbit');
  await page.keyboard.press('Control+n');
  await expect(main(page).getByRole('heading', { level: 1 })).toHaveText('New session');
  link.refuse('createSession');
  await field(page).fill('Look at the flaky test.');
  await field(page).press('Enter');
  await link.answer();
  await expect(toast(page)).toHaveText(REASON);
  await expect(field(page)).toHaveValue('Look at the flaky test.');
});

test('with a refusal on screen, ⌘Z in a field leaves the archive alone', async ({ page, link }) => {
  await botRow(page, 'Orbit').click();
  const sessions = page.getByRole('complementary', { name: 'Sessions' });
  const wrapper = sessions.getByRole('region', { name: 'Meridian' }).locator('.srw.can').first();
  const name = await wrapper.locator('.st').innerText();
  const row = sessions.locator('.srow', { hasText: name });
  await row.hover();
  await sessions.getByRole('button', { name: `Archive ${name}` }).click();
  await expect(toast(page)).toContainText('Archived');

  link.refuse('send');
  await field(page).fill('Hello');
  await field(page).press('Enter');
  await link.answer();
  await expect(toast(page)).toHaveText(REASON);
  await field(page).press('Control+z');
  await expect(row).toHaveCount(0);
});
