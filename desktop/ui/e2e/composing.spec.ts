// The Enter of an input method takes the characters that it composes: it sends and takes nothing.
// Chromium says so with `isComposing`. WebKit sends the Enter that ends a composition after
// `compositionend`, and says so by the key code 229 only.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';
import { installTauri } from './tauriFake';

const WAYS = [
  { way: 'while it composes', isComposing: true, keyCode: 13 },
  { way: 'that ends a composition in WebKit', isComposing: false, keyCode: 229 },
];

const CTRL = 2;

/** Sends one of the two Enters into the field that has the focus, as a trusted key. */
async function imeEnter(page: Page, { isComposing, keyCode }: (typeof WAYS)[number], modifiers = 0) {
  await page.evaluate(() => {
    window.addEventListener(
      'keydown',
      (e) => void (document.body.dataset.heard = `${e.key} ${e.isComposing} ${e.keyCode}`),
      { capture: true, once: true },
    );
  });
  const cdp = await page.context().newCDPSession(page);
  const compose = (text: string) =>
    cdp.send('Input.imeSetComposition', {
      text,
      selectionStart: text.length,
      selectionEnd: text.length,
    });
  if (isComposing) await compose('に');
  const key = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: keyCode, modifiers };
  // With its text, so that a form would be submitted by it.
  await cdp.send('Input.dispatchKeyEvent', { type: 'keyDown', ...key, text: '\r' });
  await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', ...key });
  // The composition is taken back: the field holds what it held.
  if (isComposing) await compose('');
  await cdp.detach();
  await expect(page.locator('body')).toHaveAttribute(
    'data-heard',
    `Enter ${isComposing} ${keyCode}`,
  );
  // Time for what must not happen.
  await page.waitForTimeout(300);
}

const main = (app: Page) => app.getByRole('main');
const composer = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const card = (app: Page) => main(app).getByRole('group', { name: /waiting for you$/ });
const receipt = (app: Page) => main(app).locator('.row.receipt').last();

async function ask(app: Page, what: string) {
  await botRow(app, 'Civic').click();
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Civic');
  await composer(app).fill(`ask ${what}`);
  await composer(app).press('Enter');
  await expect(card(app)).toBeVisible();
  return card(app);
}

for (const way of WAYS) {
  test.describe(`an Enter ${way.way}`, () => {
    test('does not send from the composer', async ({ app }) => {
      const sent = main(app).locator('.row.me').filter({ hasText: 'half a sentence' });
      await composer(app).click();
      await app.keyboard.type('half a sentence');
      await imeEnter(app, way);
      await expect(composer(app)).toHaveValue(/^half a sentence\n?$/);
      await expect(sent).toHaveCount(0);

      await app.keyboard.press('Enter');
      await expect(composer(app)).toHaveValue('');
      await expect(sent).toHaveCount(1);
    });

    test('takes no skill of the list of "/"', async ({ app }) => {
      await botRow(app, 'Civic').click();
      await composer(app).click();
      await app.keyboard.type('/meet');
      await expect(app.getByRole('listbox', { name: 'Skills' })).toBeVisible();
      await imeEnter(app, way);
      await expect(composer(app)).toHaveValue(/^\/meet\n?$/);

      await composer(app).fill('/meet');
      await expect(app.getByRole('option', { selected: true })).toContainText('/meeting-notes');
      await app.keyboard.press('Enter');
      await expect(composer(app)).toHaveValue('/meeting-notes ');
    });

    test('takes no row of the finder', async ({ app }) => {
      const finder = app.getByRole('dialog', { name: 'Search' });
      await app.keyboard.press('Control+k');
      await app.keyboard.type('MER-37');
      await imeEnter(app, way);
      await expect(finder).toBeVisible();

      await app.keyboard.press('Enter');
      await expect(finder).toBeHidden();
    });

    test('does not rename a session', async ({ app }) => {
      const field = app.getByRole('textbox', { name: 'Session title' });
      const heading = main(app).getByRole('heading', { level: 1 });
      const row = app
        .getByRole('complementary', { name: 'Sessions' })
        .locator('.srow', { hasText: 'Protocol audit' });
      await row.click();
      await row.click({ button: 'right' });
      await app.getByRole('menuitem', { name: 'Rename' }).click();
      await app.keyboard.type('Wire check');
      await imeEnter(app, way);
      await expect(field).toHaveValue('Wire check');
      await expect(heading).toHaveText('Protocol audit');

      await app.keyboard.press('Enter');
      await expect(field).toHaveCount(0);
      await expect(heading).toHaveText('Wire check');
    });

    test('picks no model', async ({ app }) => {
      const chip = app.getByTitle('Model, effort and approvals', { exact: true });
      const picker = app.getByRole('dialog', { name: 'Model, effort and approvals', exact: true });
      await chip.click();
      await picker.locator('.cc-model').click();
      await expect(picker.getByRole('textbox')).toBeFocused();
      await app.keyboard.type('Sol');
      await expect(picker.getByRole('option').first()).toContainText('GPT-6.2 Sol');
      await imeEnter(app, way);
      await expect(picker.getByRole('textbox')).toBeFocused();
      await expect(chip).not.toContainText('GPT-6.2 Sol');

      await app.keyboard.press('Enter');
      await expect(chip).toContainText('GPT-6.2 Sol');
    });

    test('with Ctrl does not allow a command', async ({ app }) => {
      await app.getByRole('button', { name: /^Needs you: \d/ }).click();
      await app.getByRole('dialog').getByRole('button', { name: /Orbit wants to run/ }).click();
      await expect(card(app)).toBeVisible();
      await composer(app).click();
      await imeEnter(app, way, CTRL);
      await expect(card(app)).toBeVisible();

      await app.keyboard.press('Control+Enter');
      await expect(receipt(app)).toContainText('Allowed once');
    });

    test('does not send a key', async ({ app }) => {
      const asked = await ask(app, 'key');
      await asked.getByLabel('Value', { exact: true }).click();
      await app.keyboard.type('made-up-7f3a');
      await imeEnter(app, way);
      await expect(asked).toBeVisible();

      await app.keyboard.press('Enter');
      await expect(receipt(app)).toContainText('Key sent');
    });

    test('does not save a login', async ({ app }) => {
      const asked = await ask(app, 'login');
      await asked.getByLabel('Password').click();
      await app.keyboard.type('made-up-7f3a');
      await asked.getByLabel('Email or user name').click();
      await app.keyboard.type('someone@example.com');
      await imeEnter(app, way);
      await expect(asked).toBeVisible();

      await app.keyboard.press('Enter');
      await expect(receipt(app)).toContainText('Login sent');
    });

    test('does not connect', async ({ page, site, core, problems }) => {
      void problems;
      const user = { username: 'ada', password: 'the-right-password' };
      await installTauri(page, { bridge: core, token: 'the-right-token', user, keychain: true });
      await page.goto(site);
      await page.getByRole('button', { name: 'Use a session token instead' }).click();
      await page.getByLabel('Session token', { exact: true }).fill('a-wrong-token');
      await page.getByLabel('Gateway address').click();
      await page.keyboard.type('http://gateway.test:9119');
      await imeEnter(page, way);
      // A wrong token is said at once, if it is tried.
      await expect(page.getByRole('alert')).toHaveCount(0);

      await page.keyboard.press('Enter');
      await expect(page.getByRole('alert')).toBeVisible();
    });
  });
}
