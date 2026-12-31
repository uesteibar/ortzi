// Where what he types goes while a card asks for a value. In the composer a key or a password would
// go to the bot, so these tests type with the keyboard only, wherever the focus is.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const VALUE = 'made-up-7f3a';
const CIVIC = 'c_civic';
const main = (app: Page) => app.getByRole('main');
const card = (app: Page) => main(app).getByRole('group', { name: 'Request waiting for you' });
const composer = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const value = (app: Page) => card(app).getByLabel('Value', { exact: true });
const receipt = (app: Page) => main(app).locator('.row.receipt').last();
const queued = (app: Page) => main(app).getByRole('group', { name: 'Queued messages' });

async function openCivic(app: Page) {
  await botRow(app, 'Civic').click();
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Civic');
}

/** Sends from the composer, as he does: the cursor is there when the card comes. */
async function ask(app: Page, what: string) {
  await openCivic(app);
  await composer(app).click();
  await app.keyboard.type(`ask ${what}`);
  await app.keyboard.press('Enter');
  await expect(card(app)).toBeVisible();
}

/** Another client brings the card, whatever he does here meanwhile. */
async function askFromElsewhere(core: string, what: string) {
  const other = new WebSocket(core);
  await new Promise((open) => (other.onopen = open));
  const params = { conversationId: CIVIC, text: `ask ${what}` };
  other.send(JSON.stringify({ id: 1, method: 'send', params }));
  await new Promise<void>((done) => {
    other.onmessage = ({ data }) => JSON.parse(String(data)).id === 1 && done();
  });
  other.close();
}

/** He types the value and Enter, and it is the answer. */
async function typedValueIsTheAnswer(app: Page) {
  await app.keyboard.type(VALUE);
  await expect(composer(app)).toHaveValue('');
  await expect(value(app)).toHaveValue(VALUE);
  await app.keyboard.press('Enter');
  await expect(receipt(app)).toContainText('Key sent');
  await expect(queued(app)).toHaveCount(0);
  expect(await app.content()).not.toContain(VALUE);
}

for (const [what, sent] of [
  ['key', 'Key sent'],
  ['sudo', 'Password sent'],
  ['unlock', 'Password sent'],
  ['code', 'Code sent'],
] as const) {
  test(`${what}: what he types when the card comes is its answer, and the cursor comes back`, async ({ app }) => {
    await ask(app, what);
    await app.keyboard.type(VALUE);
    await app.keyboard.press('Enter');
    await expect(receipt(app)).toContainText(sent);
    await expect(queued(app)).toHaveCount(0);
    expect(await app.content()).not.toContain(VALUE);
    await expect(composer(app)).toBeFocused();
  });
}

test('a login takes the name first, then the password', async ({ app }) => {
  await ask(app, 'login');
  await app.keyboard.type('someone@example.com');
  await app.keyboard.press('Tab');
  await app.keyboard.type(VALUE);
  await app.keyboard.press('Enter');
  await expect(receipt(app)).toContainText('Login sent');
  await expect(queued(app)).toHaveCount(0);
  await expect(composer(app)).toBeFocused();
});

test('a pasted key goes into the field', async ({ app, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await ask(app, 'key');
  await app.evaluate((text) => navigator.clipboard.writeText(text), VALUE);
  await app.keyboard.press('Control+v');
  await expect(value(app)).toHaveValue(VALUE);
  await expect(composer(app)).toHaveValue('');
});

for (const [how, open] of [
  ['a click', (app: Page) => botRow(app, 'Civic').click()],
  ['the keyboard', (app: Page) => botRow(app, 'Civic').press('Enter')],
  [
    'the list of what needs him',
    async (app: Page) => {
      await app.getByRole('button', { name: /^Needs you: \d/ }).click();
      await app.getByRole('dialog').getByRole('button', { name: /API key/ }).click();
    },
  ],
] as const) {
  test(`a chat that already has a card, opened with ${how}, takes what he types`, async ({ app, core }) => {
    await askFromElsewhere(core, 'key');
    await open(app);
    await expect(card(app)).toBeVisible();
    await typedValueIsTheAnswer(app);
  });
}

test('text in the composer keeps the cursor, until it is sent', async ({ app, core }) => {
  await openCivic(app);
  await composer(app).click();
  await app.keyboard.type('And tell me');
  await askFromElsewhere(core, 'key');
  await expect(card(app)).toBeVisible();
  await app.keyboard.type(' when it is done');
  await expect(composer(app)).toHaveValue('And tell me when it is done');
  await app.keyboard.press('Enter');
  await expect(queued(app)).toContainText('And tell me when it is done');

  await app.keyboard.type(VALUE);
  await expect(value(app)).toHaveValue(VALUE);
  await expect(composer(app)).toHaveValue('');
});

test('a file in the composer keeps the cursor, until it is taken off', async ({ app, core }) => {
  await openCivic(app);
  const chooser = app.waitForEvent('filechooser');
  await main(app).getByRole('button', { name: 'Attach a file' }).click();
  await (await chooser).setFiles([{ name: 'plan.md', mimeType: 'text/markdown', buffer: Buffer.from('# Plan') }]);
  await expect(composer(app)).toBeFocused();
  await askFromElsewhere(core, 'key');
  await expect(card(app)).toBeVisible();
  await expect(composer(app)).toBeFocused();
  await app.keyboard.press('Backspace');
  await typedValueIsTheAnswer(app);
});

// Each of these gives the focus to the composer when no card waits.
for (const [door, go] of [
  ['the finder closes', async (app: Page) => {
    await app.keyboard.press('Control+k');
    await expect(app.getByRole('dialog', { name: 'Search' })).toBeVisible();
    await app.keyboard.press('Escape');
  }],
  ['the models close', async (app: Page) => {
    await main(app).getByRole('button', { name: /^Model Opus 5\.6/ }).click();
    await expect(app.getByRole('dialog', { name: 'Model, effort and approvals' })).toBeVisible();
    await app.keyboard.press('Escape');
  }],
  ['he asks for the composer with its key', (app: Page) => app.keyboard.press('Control+l')],
] as const) {
  test(`after ${door}, what he types goes into the field`, async ({ app }) => {
    await ask(app, 'key');
    await go(app);
    await typedValueIsTheAnswer(app);
  });
}

test('a card that comes while the finder is open waits for it, and then has the cursor', async ({ app, core }) => {
  await openCivic(app);
  await composer(app).click();
  await app.keyboard.press('Control+k');
  const search = app.getByRole('dialog', { name: 'Search' }).getByRole('combobox');
  await expect(search).toBeFocused();
  await askFromElsewhere(core, 'key');
  await expect(card(app)).toBeVisible();
  await app.keyboard.type('orbit');
  await expect(search).toHaveValue('orbit');
  await app.keyboard.press('Escape');
  await typedValueIsTheAnswer(app);
});

test('he can still write to the bot when he goes into the composer himself', async ({ app }) => {
  await ask(app, 'sudo');
  await composer(app).click();
  await app.keyboard.type('Restart the other one too');
  await app.keyboard.press('Enter');
  await expect(queued(app)).toContainText('Restart the other one too');
  await expect(card(app)).toBeVisible();
});

test('a file that he adds under a card keeps the cursor in the composer', async ({ app }) => {
  await ask(app, 'key');
  const chooser = app.waitForEvent('filechooser');
  await main(app).getByRole('button', { name: 'Attach a file' }).click();
  await (await chooser).setFiles([{ name: 'plan.md', mimeType: 'text/markdown', buffer: Buffer.from('# Plan') }]);
  await expect(composer(app)).toBeFocused();
  await app.keyboard.type('Read this first');
  await expect(composer(app)).toHaveValue('Read this first');
  await expect(value(app)).toHaveValue('');
});
