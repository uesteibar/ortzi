// Connection cards for MCP tool servers: single key, key + setting, connecting, failed + retry,
// replace key, update diff, no-field remove, multi-row steps, reduced motion, and long names.
import type { Page } from '@playwright/test';
import { botRow, expect, expectCalm, test } from './harness';

const VALUE = 'made-up-conn-7f3a';
const main = (app: Page) => app.getByRole('main');
const card = (app: Page) => main(app).getByRole('group', { name: /waiting for you$/ });
const composer = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const receipt = (app: Page) => main(app).locator('.row.receipt').last();

async function ask(app: Page, what: string) {
  await botRow(app, 'Civic').click();
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Civic');
  await composer(app).fill(`ask ${what}`);
  await composer(app).press('Enter');
  await expect(card(app)).toBeVisible();
  return card(app);
}

test('one key: focus moves to the masked field without clicking, Enter sends, and no secret leaks', async ({
  app,
}) => {
  const asked = await ask(app, 'connect');
  await expect(asked.getByRole('heading')).toHaveText('Civic wants to add linear');
  await expect(asked).toContainText('npx -y @example/linear-mcp');
  await expect(asked).toContainText('A tool server on the gateway. It gets this key.');
  await expect(asked).toContainText('Saved on the gateway. The bot does not see it.');
  await expectCalm(app, 'Message Civic');

  const field = asked.getByLabel('LINEAR_API_KEY', { exact: true });
  await expect(field).toHaveAttribute('type', 'password');
  await expect(field).toBeFocused();
  const send = asked.getByRole('button', { name: 'Send' });
  await expect(send).toBeDisabled();

  // Type without clicking first, press Enter: reaches the card, nothing queued or sent in chat.
  await app.keyboard.type(VALUE);
  await expect(send).toBeEnabled();
  await app.keyboard.press('Enter');

  await expect(asked).toContainText('Connecting…');
  await expect(asked.locator('.req-spin')).toBeVisible();
  await expect(asked.locator('input')).toHaveCount(0);
  await expect(asked.getByRole('button', { name: 'Skip' })).toBeVisible();

  await expect(receipt(app)).toContainText('Key sent · linear added, 12 tools');
  await expect(card(app)).toBeHidden();
  await expect(app.getByRole('group', { name: 'Queued messages' })).toHaveCount(0);
  expect(await app.content()).not.toContain(VALUE);
  const stored = await app.evaluate(() => JSON.stringify({ ...localStorage, ...sessionStorage }));
  expect(stored).not.toContain(VALUE);
  await expect(composer(app)).toBeFocused();
});

test('key and setting: mono labels, default plain value, primary Add button, and composer stays separate', async ({
  app,
}) => {
  const asked = await ask(app, 'connect two');
  await expect(asked.getByRole('heading')).toHaveText('Civic wants to add weather');
  await expect(asked).toContainText('A tool server on the gateway. It gets these values.');

  const keyField = asked.getByLabel('WEATHER_API_KEY', { exact: true });
  const unitsField = asked.getByLabel('WEATHER_UNITS', { exact: true });
  await expect(keyField).toHaveAttribute('type', 'password');
  await expect(unitsField).toHaveAttribute('type', 'text');
  await expect(unitsField).toHaveValue('metric');
  await expect(keyField).toBeFocused();

  const add = asked.getByRole('button', { name: 'Add', exact: true });
  await expect(add).toBeDisabled();

  // Typing in composer queues instead of answering the card.
  await composer(app).click();
  await composer(app).fill('Also check tomorrow');
  await composer(app).press('Enter');
  await expect(app.getByRole('group', { name: 'Queued messages' })).toContainText('Also check tomorrow');
  await expect(card(app)).toBeVisible();

  await keyField.click();
  await app.keyboard.type(VALUE);
  await expect(add).toBeEnabled();
  await add.click();

  await expect(receipt(app)).toContainText('Key sent · weather added, 4 tools');
  expect(await app.content()).not.toContain(VALUE);
});

test('failed connect shows error line, clears the field, and retries cleanly', async ({ app }) => {
  const asked = await ask(app, 'connect fail');
  const field = asked.getByLabel('LINEAR_API_KEY', { exact: true });
  await expect(field).toBeFocused();
  await app.keyboard.type('wrong-made-up-1');
  await app.keyboard.press('Enter');

  await expect(asked.locator('.req-why.req-bad')).toHaveText(
    'It did not connect: 401 Unauthorized. Check the key.',
  );
  const retryField = asked.getByLabel('LINEAR_API_KEY', { exact: true });
  await expect(retryField).toHaveValue('');
  await expect(retryField).toBeFocused();

  await app.keyboard.type(VALUE);
  await app.keyboard.press('Enter');
  await expect(receipt(app)).toContainText('Key sent · linear added, 12 tools');
  expect(await app.content()).not.toContain('wrong-made-up-1');
  expect(await app.content()).not.toContain(VALUE);
});

test('replace a key, update diff, no-field remove, and multi-row steps', async ({ app }) => {
  // Replace key
  const swap = await ask(app, 'connect swap');
  await expect(swap.getByRole('heading')).toHaveText('Civic wants to replace the key of linear');
  await expect(swap).toContainText('Its settings stay. The old key goes.');
  await expect(swap.getByLabel('LINEAR_API_KEY')).toBeFocused();
  await app.keyboard.type(VALUE);
  await app.keyboard.press('Enter');
  await expect(receipt(app)).toContainText('Key replaced · linear, 12 tools');
  await expect(main(app).locator('.status')).toBeHidden();

  // Remove (no fields, Allow + Skip)
  await expect(composer(app)).toBeFocused();
  await composer(app).fill('ask connect remove');
  await composer(app).press('Enter');
  const rm = card(app);
  await expect(rm.getByRole('heading')).toHaveText('Civic wants to remove linear');
  await expect(rm.locator('input')).toHaveCount(0);
  await expect(rm).not.toContainText('Saved on the gateway');
  await rm.getByRole('button', { name: 'Allow', exact: true }).click();
  await expect(receipt(app)).toContainText('Removed linear');
  await expect(main(app).locator('.status')).toBeHidden();

  // Multi-row (1 of 2 -> skip -> 2 of 2)
  await composer(app).fill('ask connect pair');
  await composer(app).press('Enter');
  const pair = card(app);
  await expect(pair).toContainText('1 of 2');
  await expect(pair.getByRole('heading')).toHaveText('Civic wants to add linear');
  await pair.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(pair).toContainText('2 of 2');
  await expect(pair.getByRole('heading')).toHaveText('Civic wants to add weather');
  await pair.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(card(app)).toBeHidden();
});

test('connecting spinner stands still with reduced motion and long names do not overflow', async ({
  app,
}) => {
  await app.emulateMedia({ reducedMotion: 'reduce' });
  const wait = await ask(app, 'connect wait');
  await expect(wait).toContainText('Connecting…');
  const anim = await wait.locator('.req-spin').evaluate((el) => getComputedStyle(el).animationName);
  expect(anim).toBe('none');
  await wait.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(receipt(app)).toContainText('Skipped');
  await expect(main(app).locator('.status')).toBeHidden();

  // Long real-length server name and npx command must not overflow the card.
  await composer(app).fill('ask connect long');
  await composer(app).press('Enter');
  const longCard = card(app);
  await expect(longCard.getByRole('heading')).toHaveText(
    'Civic wants to add linear-issues-and-projects-server',
  );
  const overflows = await longCard.evaluate((node) => {
    const cardBox = node.getBoundingClientRect();
    return [...node.querySelectorAll('h2, pre, p, label, button, input')]
      .filter((el) => el.getBoundingClientRect().right > cardBox.right + 1 || el.scrollWidth > el.clientWidth + 1)
      .map((el) => el.textContent || el.tagName);
  });
  expect(overflows).toEqual([]);
});
