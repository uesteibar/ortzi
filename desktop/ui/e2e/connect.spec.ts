// The app's own screens: Connect and leaving. They exist inside the app only, so the page gets a
// stand-in for Tauri's IPC.
import { readFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { bots, botRow, expect, test as base } from './harness';
import { watch } from './moving';
import { installTauri, SLOW_HOST } from './tauriFake';

const ADDRESS = 'http://gateway.test:9119';
const TOKEN = 'the-right-token';
const USER = { username: 'ada', password: 'the-right-password' };

const config = new URL('../../app/tauri.conf.json', import.meta.url);
const appPolicy = (
  JSON.parse(readFileSync(config, 'utf8')) as { app: { security: { csp: string } } }
).app.security.csp;

const test = base.extend<{ keychain: boolean; first: Page }>({
  keychain: [true, { option: true }],
  /** The app on its first run. */
  first: async ({ page, site, core, keychain, problems }, use) => {
    void problems;
    await installTauri(page, { bridge: core, token: TOKEN, user: USER, keychain });
    await page.goto(site);
    await expect(page.getByText('Connect to your Hermes gateway.')).toBeVisible();
    await use(page);
  },
});

const address = (page: Page) => page.getByLabel('Gateway address');
const token = (page: Page) => page.getByLabel('Session token', { exact: true });
const connect = (page: Page) => page.getByRole('button', { name: 'Connect', exact: true });
const mark = (page: Page) => bots(page).getByRole('button', { name: 'Ortzi' });
const settings = (page: Page) => page.getByRole('dialog', { name: 'Settings' });
const username = (page: Page) => page.getByLabel('Username');
const password = (page: Page) => page.getByLabel('Password', { exact: true });
const toToken = (page: Page) => page.getByRole('button', { name: 'Use a session token instead' });
const toPassword = (page: Page) => page.getByRole('button', { name: 'Use a password instead' });
const noKeychain = /No system keychain/;

/** The session token's form, filled in. */
async function fill(page: Page, at: string, secret: string) {
  await toToken(page).click();
  await address(page).click();
  await page.keyboard.type(at);
  await token(page).click();
  await page.keyboard.type(secret);
}

async function fillPassword(page: Page, secret: string) {
  await address(page).fill(ADDRESS);
  await username(page).click();
  await page.keyboard.type(USER.username);
  await password(page).click();
  await page.keyboard.type(secret);
}

test('the first run asks for a username and a password, hidden', async ({ first: page }) => {
  await expect(page.getByRole('heading', { name: 'Ortzi' })).toBeVisible();
  await expect(address(page)).toHaveAttribute('placeholder', 'http://host:9119');
  await expect(username(page)).toBeVisible();
  await expect(password(page)).toHaveAttribute('type', 'password');
  await page.getByRole('button', { name: 'Show password' }).click();
  await expect(password(page)).toHaveAttribute('type', 'text');
  await page.getByRole('button', { name: 'Hide password' }).click();
  await expect(password(page)).toHaveAttribute('type', 'password');
  await expect(token(page)).toHaveCount(0);
  await expect(connect(page)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Try the demo' })).toBeVisible();
  await expect(page.getByText(noKeychain)).toBeHidden();
});

test('the link swaps to the session token and back', async ({ first: page }) => {
  await fillPassword(page, USER.password);
  await page.getByRole('button', { name: 'Show password' }).click();
  await toToken(page).click();
  // The token starts hidden, whatever the password was.
  await expect(token(page)).toHaveAttribute('type', 'password');
  await expect(token(page)).toHaveValue('');
  await expect(username(page)).toHaveCount(0);
  await expect(password(page)).toHaveCount(0);
  await toPassword(page).click();
  await expect(username(page)).toHaveValue(USER.username);
  await expect(password(page)).toHaveValue(USER.password);
  await expect(token(page)).toHaveCount(0);
  await expect(address(page)).toHaveValue(ADDRESS);
});

test('a password signs in, also the next time, until he disconnects', async ({ first: page }) => {
  await fillPassword(page, USER.password);
  await page.keyboard.press('Enter');
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await page.reload();
  await expect(botRow(page, 'Orbit')).toBeVisible();

  await mark(page).click();
  await settings(page).getByRole('button', { name: 'Disconnect' }).click();
  await expect(connect(page)).toBeVisible();
  await expect(address(page)).toHaveValue('');
  await expect(username(page)).toHaveValue('');
  await expect(password(page)).toHaveValue('');
});

test('a refused sign-in says why and asks for the password again', async ({ first: page }) => {
  await fillPassword(page, 'the-wrong-password');
  await connect(page).click();
  const alert = page.getByRole('alert');
  await expect(alert).toHaveText('The gateway refused the username or the password');
  await expect(address(page)).toHaveValue(ADDRESS);
  await expect(username(page)).toHaveValue(USER.username);
  await expect(password(page)).toHaveValue('');
  await expect(connect(page)).toBeEnabled();
  // The message was about the password, so it does not follow to the token.
  await toToken(page).click();
  await expect(alert).toHaveCount(0);
});

// Long, with nowhere to break: the message that names it has to stay inside the form.
const LONG_ADDRESS = 'http://averylonggatewayhostnamebehindaproxysomewhereelse.example.test:9119';

test('an address that the gateway does not accept is said under the fields', async ({
  first: page,
}) => {
  const message = `The gateway does not accept the address ${LONG_ADDRESS}`;
  await page.evaluate((said) => Object.assign(window, { connectFailure: said }), message);
  await fill(page, ADDRESS, TOKEN);
  await connect(page).click();

  const alert = page.getByRole('alert');
  await expect(alert).toHaveText(message);
  const [field, said, button] = await Promise.all(
    [token(page), alert, connect(page)].map(async (part) => (await part.boundingBox())!),
  );
  expect(said.y).toBeGreaterThanOrEqual(field.y + field.height);
  expect(said.y + said.height).toBeLessThanOrEqual(button.y);
  expect(await alert.evaluate((node) => node.scrollWidth - node.clientWidth)).toBe(0);
  // What he typed is still there, for another try.
  await expect(address(page)).toHaveValue(ADDRESS);
  await expect(token(page)).toHaveValue(TOKEN);
  await expect(connect(page)).toBeEnabled();
});

test('while it connects, the button shows it and the fields are locked', async ({
  first: page,
}) => {
  await fill(page, `http://${SLOW_HOST}`, TOKEN);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Connecting…' })).toBeDisabled();
  await expect(address(page)).not.toBeEditable();
  await expect(token(page)).not.toBeEditable();
  await expect(toPassword(page)).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Try the demo' })).toBeDisabled();
  await page.evaluate('window.answerConnect()');
  await expect(botRow(page, 'Orbit')).toBeVisible();
});

test('a gateway that answers opens the bots, also the next time, until he disconnects', async ({
  first: page,
}) => {
  await fill(page, ADDRESS, TOKEN);
  await connect(page).click();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await page.reload();
  await expect(botRow(page, 'Orbit')).toBeVisible();

  await mark(page).click();
  await expect(settings(page)).toContainText(ADDRESS);
  await page.keyboard.press('Escape');
  await expect(settings(page)).toBeHidden();
  await mark(page).click();
  await settings(page).getByRole('button', { name: 'Disconnect' }).click();
  await expect(connect(page)).toBeVisible();
  await expect(address(page)).toHaveValue('');
});

test('after a sign-in the bots come in one after the other; the next start shows them still', async ({
  first: page,
}) => {
  await fill(page, ADDRESS, TOKEN);
  const seen = await watch(page, 900);
  await connect(page).click();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  // Their signs wait until the rows are in, then open.
  const signs = bots(page).locator(
    '[data-bot] [data-st="work"], [data-bot] [data-st="needs"], [data-bot] [data-st="unread"]',
  );
  expect(await signs.count()).toBe(0);
  const rows = (await seen()).moved.filter((one) => one.startsWith('bot '));
  const delays = rows.map((one) => Number(one.split(' ')[2]));
  expect(delays.length).toBeGreaterThan(2);
  expect(delays).toEqual([...delays].sort((a, b) => a - b));
  expect(new Set(delays).size).toBe(delays.length);
  expect(Math.max(...delays) + 240).toBeLessThanOrEqual(600);
  await expect(signs.first()).toBeVisible();

  await page.reload();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  const moving = () =>
    document.getAnimations().filter((one) => {
      const node = (one.effect as KeyframeEffect | null)?.target;
      return node instanceof HTMLElement && node.dataset.bot !== undefined && one.id === 'arrive';
    }).length;
  expect(await page.evaluate(moving)).toBe(0);
});

test('the demo opens the bots and can be left', async ({ first: page }) => {
  await page.getByRole('button', { name: 'Try the demo' }).click();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await mark(page).click();
  await expect(settings(page)).toContainText('Demo');
  await settings(page).getByRole('button', { name: 'Leave the demo' }).click();
  await expect(connect(page)).toBeVisible();
});

test('inside the app the Mac keys do what the design says', async ({ first: page }) => {
  await page.getByRole('button', { name: 'Try the demo' }).click();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  const title = page.getByRole('main').getByRole('heading', { level: 1 });
  const sessions = page.getByRole('complementary', { name: 'Sessions' });

  await page.keyboard.press('Meta+2');
  await expect(title).toHaveText('Sentinel');
  await page.keyboard.press('Meta+1');
  await expect(title).toHaveText('Orbit');
  await page.keyboard.press('Meta+k');
  await expect(page.getByRole('dialog', { name: 'Search' })).toBeVisible();
  await page.keyboard.press('Meta+k');
  await expect(page.getByRole('dialog', { name: 'Search' })).toBeHidden();

  await page.keyboard.press('Meta+b');
  await expect(
    page.getByRole('button', { name: 'Show the bots as faces only' }),
  ).toBeVisible();
  await expect(sessions).toBeVisible();
  await page.keyboard.press('Meta+.');
  await expect(sessions).toBeHidden();
  await page.keyboard.press('Meta+.');

  await page.keyboard.press('Meta+n');
  await expect(title).toHaveText('New session');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Meta+Shift+N');
  await expect(page.getByRole('dialog', { name: /New session/ })).toBeVisible();
  await page.keyboard.press('Escape');

  // Archive with E, and take it back.
  const wrapper = sessions.getByRole('region', { name: 'Meridian' }).locator('.srw.can').first();
  const row = sessions.locator('.srow', { hasText: await wrapper.locator('.st').innerText() });
  await row.focus();
  await page.keyboard.press('e');
  await expect(row).toHaveCount(0);
  await page.keyboard.press('Meta+z');
  await expect(row).toBeVisible();
});

// A plain browser has no policy, the app's window does. A breach is a console error, which fails.
test('under the content security policy of the app, the screens work', async ({
  first: page,
  site,
  core,
}) => {
  // The stand-in reaches its bridge by WebSocket, where the app has its IPC.
  const policy = appPolicy.replace('connect-src', `connect-src ${new URL(core).origin}`);
  await page.route(`${site}/`, async (route) => {
    const response = await route.fetch();
    await route.fulfill({
      response,
      headers: { ...response.headers(), 'content-security-policy': policy },
    });
  });
  // Chromium counts a page served by the test as remote, and asks before it reaches loopback.
  await page.context().grantPermissions(['local-network-access']);
  await page.reload();
  await page.getByRole('button', { name: 'Try the demo' }).click();
  await botRow(page, 'Orbit').click();
  await page
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-378/ })
    .click();
  await expect(page.getByRole('group', { name: 'Queued messages' })).toBeVisible();
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('dialog', { name: 'Search' })).toBeVisible();
  await page.keyboard.press('Escape');
  await mark(page).click();
  await expect(settings(page)).toBeVisible();
});

test.describe('on a machine with no keychain', () => {
  test.use({ keychain: false });

  test('Connect says that the token is not kept', async ({ first: page }) => {
    await expect(page.getByText(noKeychain)).toBeVisible();
  });
});

test('a browser has no Connect screen and nothing to leave', async ({ app: page }) => {
  await expect(page.getByText('Connect to your Hermes gateway.')).toBeHidden();
  await expect(mark(page)).toHaveCount(0);
});
