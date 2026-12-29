// A conversation that was asked for and is not here yet. A gateway takes its time to read a
// history; the fixture is made to, by holding its snapshots back.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

async function slowHistory(page: Page, bridge: string) {
  const held: string[] = [];
  let holding = false;
  let send = (_message: string) => {};
  await page.routeWebSocket(bridge, (socket) => {
    const core = socket.connectToServer();
    send = (message) => socket.send(message);
    core.onMessage((message) => {
      const text = String(message);
      if (holding && (JSON.parse(text) as { event?: string }).event === 'conversation') {
        held.push(text);
      } else send(text);
    });
  });
  return {
    hold: () => void (holding = true),
    arrive() {
      holding = false;
      for (const message of held.splice(0)) send(message);
    },
  };
}

const main = (page: Page) => page.getByRole('main');
const loading = (page: Page) => main(page).getByRole('status').filter({ hasText: 'Loading…' });
const heading = (page: Page, name: string) => main(page).getByRole('heading', { name });
const field = (page: Page) => main(page).getByRole('textbox');
const open = (page: Page, site: string, core: string) =>
  page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);

test('the first conversation says that it is loading, then is there', async ({ page, site, core }) => {
  const history = await slowHistory(page, core);
  history.hold();
  await open(page, site, core);

  await expect(loading(page)).toBeVisible();
  await expect(field(page)).toHaveCount(0);

  history.arrive();
  await expect(heading(page, 'Orbit')).toBeVisible();
  await expect(field(page)).toBeVisible();
  await expect(loading(page)).toHaveCount(0);
});

test('a slow one takes the place of the last, and a quick one does so without a flash', async ({
  page,
  site,
  core,
}) => {
  const history = await slowHistory(page, core);
  await page.clock.install();
  await open(page, site, core);
  await expect(heading(page, 'Orbit')).toBeVisible();
  await page.clock.pauseAt(Date.now() + 60_000);

  history.hold();
  await botRow(page, 'Juno').click();
  // For a moment the last one stays: most arrive within it.
  await page.clock.runFor(100);
  await expect(heading(page, 'Orbit')).toBeVisible();
  await expect(loading(page)).toHaveCount(0);

  // Then it goes, and with it the field that would still write to it.
  await page.clock.runFor(1000);
  await expect(loading(page)).toBeVisible();
  await expect(heading(page, 'Orbit')).toHaveCount(0);
  await expect(field(page)).toHaveCount(0);

  history.arrive();
  await expect(heading(page, 'Juno')).toBeVisible();
  await expect(loading(page)).toHaveCount(0);
});
