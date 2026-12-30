// What the UI says when the core is away from its gateway, or refuses an intent. The fixture core
// is always online and refuses little, so the test stands between it and the page.
import type { Page } from '@playwright/test';
import type { Connection, Push, Roster } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

const REASON = 'Not built yet';

interface Link {
  /** What the roster says about the gateway from now on. `null` is online. */
  connection(next: Connection | null, roster?: Partial<Roster>): void;
  /** Calls of this method are held until `answer`, then refused. */
  refuse(method: string): void;
  answer(): Promise<void>;
}

const test = base.extend<{ link: Link }>({
  link: async ({ page, site, core, problems }, use) => {
    void problems;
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
        if (!refused.has(call.method)) return server.send(message);
        const error = { type: 'refused', reason: REASON };
        held.push(() => socket.send(JSON.stringify({ id: call.id, error })));
      });
    });
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await expect(botRow(page, 'Orbit')).toBeVisible();

    await use({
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

async function openRunning(page: Page) {
  await botRow(page, 'Orbit').click();
  await page
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-378/ })
    .click();
  await expect(page.getByRole('group', { name: 'Queued messages' })).toBeVisible();
}

test('a line on the chat says that the gateway is away, and the bots stay', async ({
  page,
  link,
}) => {
  await expect(line(page)).toBeHidden();
  link.connection({ state: 'connecting', message: null });
  await expect(line(page)).toHaveText('Connecting…');
  link.connection({ state: 'offline', message: 'The gateway cannot be reached' });
  await expect(line(page)).toHaveText('Offline · The gateway cannot be reached');
  await expect(botRow(page, 'Orbit')).toBeVisible();
  const chat = (await main(page).boundingBox())!;
  const strip = (await line(page).boundingBox())!;
  expect([strip.x, strip.y, strip.width]).toEqual([chat.x, 0, chat.width]);
  link.connection(null);
  await expect(line(page)).toBeHidden();
});

test('the line also shows before there is a bot to show', async ({ page, site, core }) => {
  await page.routeWebSocket(core, (socket) => {
    const roster: Roster = {
      revision: 1,
      needsYou: [],
      pinned: [],
      bots: [],
      connection: { state: 'offline', message: 'The gateway cannot be reached' },
    };
    socket.onMessage(() => {});
    socket.send(JSON.stringify({ event: 'roster', payload: roster }));
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await expect(line(page)).toHaveText('Offline · The gateway cannot be reached');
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
