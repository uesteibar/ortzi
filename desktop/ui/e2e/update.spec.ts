// Updates of the Mac app, on a stand-in for its updater: the line, the panel, "Later" and
// "What's new". The download and the signature are the updater's own, and only a release proves them.
import type { Page } from '@playwright/test';
import { bots, botRow, expect, test } from './harness';
import { installTauri, type FakeApp, type FakeOffer } from './tauriFake';

const release = (version: string, title: string) => ({
  version,
  date: '2027-01-01',
  changes: [{ title, text: `The text of ${title}.` }],
});
const OFFER: FakeOffer = {
  version: '0.4.0',
  releases: [
    release('0.4.0', 'Newest thing'),
    release('0.3.0', 'Thing between'),
    release('0.2.0', 'Thing he has'),
  ],
};

const line = (page: Page) => bots(page).getByRole('button', { name: /^Update available/ });
const panel = (page: Page, name: string | RegExp = /^Update/) =>
  page.getByRole('dialog', { name });
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click();
const run = (page: Page, code: string) => page.evaluate(code);
const field = (page: Page) => page.getByRole('main').getByRole('textbox', { name: 'Message' });

async function open(page: Page, site: string, core: string, built?: FakeApp['release']) {
  await installTauri(page, { bridge: core, token: 'any', keychain: true, release: built });
  await page.goto(site);
}

async function demo(page: Page) {
  await press(page, 'Try the demo');
  await expect(botRow(page, 'Orbit')).toBeVisible();
}

const older = { version: '0.2.0', offer: OFFER };

async function findNews(page: Page) {
  await page.keyboard.press('Control+k');
  const finder = page.getByRole('dialog', { name: /./ }).filter({ has: page.getByRole('combobox') });
  await expect(finder.getByRole('option').first()).toBeVisible();
  return finder.getByRole('option', { name: 'What’s new' });
}

test('a build without an updater shows nothing of it', async ({ page, site, core, problems }) => {
  void problems;
  await open(page, site, core);
  await demo(page);

  await expect(await findNews(page)).toHaveCount(0);
  await expect(line(page)).toHaveCount(0);
  expect(await run(page, 'window.updater.checks')).toBe(0);
});

test('a newer release shows a line, and its panel the notes between the two versions', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, older);
  await demo(page);
  await expect(line(page)).toHaveAccessibleName('Update available · 0.4.0');
  // Also when the bots are too many for the window.
  await page.setViewportSize({ width: 900, height: 320 });
  await expect(line(page)).toBeInViewport({ ratio: 1 });

  await line(page).click();

  await expect(panel(page, 'Update 0.4.0')).toContainText('Newest thing');
  await expect(panel(page)).toContainText('Thing between');
  await expect(panel(page)).not.toContainText('Thing he has');
  await expect(panel(page)).not.toContainText('not sent');
  expect(await run(page, 'window.updater.installs')).toBe(0);
});

test('Later hides the line until the next start', async ({ page, site, core, problems }) => {
  void problems;
  await open(page, site, core, older);
  await demo(page);
  await line(page).click();

  await press(page, 'Later');

  await expect(panel(page)).toHaveCount(0);
  await expect(line(page)).toHaveCount(0);
  await page.reload();
  await expect(line(page)).toBeVisible();
});

test('an install shows its progress, and a failure says why and leaves the app', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, older);
  await demo(page);
  await line(page).click();

  await press(page, 'Update and restart');
  await run(page, 'window.downloaded(40)');

  await expect(panel(page)).toContainText('Downloading · 40%');
  await expect(panel(page).getByRole('progressbar')).toHaveAttribute('value', '40');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(panel(page)).toBeVisible();
  await expect(panel(page).getByRole('button')).toHaveCount(0);

  await run(page, 'window.failInstall("The download failed: the network is gone")');

  await expect(panel(page).getByRole('alert')).toHaveText(
    'The download failed: the network is gone',
  );
  await expect(page.getByRole('button', { name: 'Update and restart' })).toBeEnabled();
  await page.keyboard.press('Escape');
  await expect(panel(page)).toHaveCount(0);
  await expect(botRow(page, 'Orbit')).toBeVisible();
});

test('the panel says before the restart that typed text would be lost', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, older);
  await demo(page);
  await botRow(page, 'Orbit').click();
  await field(page).fill('half a sentence');

  await line(page).click();

  await expect(panel(page)).toContainText('You have something that is not sent');
});

test('a message that waits in the queue counts as not sent', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, older);
  await demo(page);
  await botRow(page, 'Orbit').click();
  const sessions = page.getByRole('complementary', { name: 'Sessions' });
  await sessions.getByRole('button', { name: /MER-378/ }).click();
  await expect(page.getByRole('group', { name: 'Queued messages' })).toBeVisible();
  // He goes elsewhere, and the queue is no longer on screen.
  await botRow(page, 'Orbit').click();
  await expect(page.getByRole('group', { name: 'Queued messages' })).toHaveCount(0);

  await line(page).click();

  await expect(panel(page)).toContainText('You have something that is not sent');
});

test('“Check for updates…” says what came of it, also before a sign-in', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, { version: '0.2.0' });
  await expect.poll(() => run(page, 'window.updater.checks')).toBe(1);
  await expect(panel(page)).toHaveCount(0);

  await run(page, 'window.chooseCheckForUpdates()');
  await expect(panel(page, 'Updates')).toContainText('Ortzi 0.2.0 is the newest version.');
  await press(page, 'Close');

  await run(page, 'window.updater.fails = "no network"');
  await run(page, 'window.chooseCheckForUpdates()');
  await expect(panel(page)).toContainText('The check failed: no network');
  await press(page, 'Close');

  await run(page, 'window.updater.fails = null');
  await run(page, `window.publish(${JSON.stringify(OFFER)})`);
  await run(page, 'window.chooseCheckForUpdates()');
  await expect(panel(page, 'Update 0.4.0')).toContainText('Newest thing');
});

test('it looks again after six hours', async ({ page, site, core, problems }) => {
  void problems;
  await page.clock.install();
  await open(page, site, core, { version: '0.2.0' });
  await demo(page);
  await run(page, `window.publish(${JSON.stringify(OFFER)})`);

  await page.clock.fastForward('05:00:00');
  await expect(line(page)).toHaveCount(0);
  await page.clock.fastForward('01:10:00');

  await expect(line(page)).toBeVisible();
});

test('the first start after an update shows what is new, once', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await open(page, site, core, { version: '0.2.0' });
  await demo(page);
  // A first install has nothing to be new against.
  await expect(panel(page, 'What’s new')).toHaveCount(0);
  await run(page, 'localStorage.setItem("ortzi.seenVersion", "0.1.0")');

  await page.reload();

  await expect(panel(page, 'What’s new')).toContainText('Voice notes');
  await press(page, 'Close');
  await page.reload();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await expect(panel(page, 'What’s new')).toHaveCount(0);
});

test('“What’s new” is also in the finder', async ({ page, site, core, problems }) => {
  void problems;
  await open(page, site, core, { version: '0.2.0' });
  await demo(page);

  await (await findNews(page)).click();

  await expect(panel(page, 'What’s new')).toContainText('Voice notes');
});
