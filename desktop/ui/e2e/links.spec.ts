// Links in a reply and in a message of his. The fixture has none in a reply, so one of its replies
// is rewritten on its way here.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';
import { installTauri } from './tauriFake';

const REPLY = 'The station has two morning slots in that range.';
const LINKS =
  'Read [the page](https://example.test/a), not [a file](file:///etc/passwd), ' +
  '[an app](ortzi://x) or [this one](/elsewhere).';

async function replyWithLinks(page: Page, bridge: string) {
  await page.routeWebSocket(bridge, (socket) => {
    const core = socket.connectToServer();
    core.onMessage((message) => socket.send(String(message).replace(REPLY, LINKS)));
  });
}

const main = (page: Page) => page.getByRole('main');
const link = (page: Page, name: string) => main(page).getByRole('link', { name });

test('a browser opens a web link in a new tab, and nothing else', async ({ page, site, core }) => {
  await replyWithLinks(page, core);
  await page.context().route('https://example.test/**', (route) => route.fulfill({ body: 'ok' }));
  const app = `${site}/?bridge=${encodeURIComponent(core)}`;
  await page.goto(app);
  await botRow(page, 'Juno').click();

  const [tab] = await Promise.all([
    page.waitForEvent('popup'),
    link(page, 'the page').click(),
  ]);
  await expect(tab).toHaveURL('https://example.test/a');
  await expect(page).toHaveURL(app);

  // The others are text: there is nothing to follow.
  await expect(main(page).getByText('Read the page, not a file, an app or this one.')).toBeVisible();
  await expect(main(page).getByRole('link')).toHaveCount(1);
  await main(page).getByText('this one', { exact: true }).click();
  await expect(page).toHaveURL(app);
  expect(page.context().pages()).toHaveLength(2);
});

test('the app gives a web link to the system’s browser', async ({ page, site, core }) => {
  await installTauri(page, { bridge: core, token: 'fake', keychain: true });
  await replyWithLinks(page, core);
  await page.goto(site);
  await page.getByRole('button', { name: 'Demo' }).click();
  await botRow(page, 'Juno').click();

  await link(page, 'the page').click();
  await link(page, 'the page').click({ button: 'middle' });
  await link(page, 'the page').press('Enter');
  // The right button opens a menu: nothing is asked for.
  await link(page, 'the page').click({ button: 'right' });

  const opened = () => page.evaluate(() => (window as { opened?: string[] }).opened);
  await expect.poll(opened).toEqual(Array(3).fill('https://example.test/a'));
  expect(page.context().pages()).toHaveLength(1);
  await expect(page).toHaveURL(`${site}/`);
});

test('the app says why a link did not open', async ({ page, site, core }) => {
  const noBrowser = 'No browser was found';
  await installTauri(page, { bridge: core, token: 'fake', keychain: true, noBrowser });
  await replyWithLinks(page, core);
  await page.goto(site);
  await page.getByRole('button', { name: 'Demo' }).click();
  await botRow(page, 'Juno').click();

  await link(page, 'the page').click();
  await expect(page.getByRole('status').filter({ hasText: noBrowser })).toBeVisible();
});

const LONG = `https://example.org/${'a-very-long-segment/'.repeat(12)}1?b=2#c`;

test('an address in his message is a link that stays inside its bubble', async ({
  page,
  site,
  core,
}) => {
  await installTauri(page, { bridge: core, token: 'fake', keychain: true });
  await page.goto(site);
  await page.getByRole('button', { name: 'Demo' }).click();
  await botRow(page, 'Civic').click();
  // Its chat, not the one before: that one has a composer too.
  await expect(main(page).getByRole('heading', { name: 'Civic' })).toBeVisible();
  const field = main(page).getByRole('textbox', { name: 'Message' });
  await field.fill(`Look at ${LONG}.\nAnd **this** is as I typed it, \`ftp://example.org\` too`);
  await field.press('Enter');

  const bubble = main(page).locator('.row.me .bubble').last();
  const own = bubble.getByRole('link');
  await expect(own).toHaveText(LONG);
  await expect(own).toHaveAttribute('href', LONG);
  await expect(own).toHaveCSS('text-decoration-line', 'underline');
  // The rest of his words are not markdown.
  await expect(bubble).toContainText(`Look at ${LONG}.\nAnd **this** is as I typed it`, {
    useInnerText: true,
  });
  await expect(bubble.locator('code')).toHaveText('ftp://example.org');

  // The address wraps: the bubble keeps its width, and nothing reaches out of it.
  const fits = await bubble.evaluate((node) => {
    const box = node.getBoundingClientRect();
    const row = node.parentElement!.getBoundingClientRect();
    const lines = [...node.querySelector('a')!.getClientRects()];
    return {
      wraps: lines.length > 1,
      inside: lines.every((line) => line.left >= box.left && line.right <= box.right),
      narrow: box.width <= Math.min(560, row.width * 0.78) + 1,
      overflow: node.scrollWidth - node.clientWidth,
    };
  });
  expect(fits).toEqual({ wraps: true, inside: true, narrow: true, overflow: 0 });

  await own.click();
  const opened = () => page.evaluate(() => (window as { opened?: string[] }).opened);
  await expect.poll(opened).toEqual([LONG]);
});
