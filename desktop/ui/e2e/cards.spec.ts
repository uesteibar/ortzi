// A card of every kind that the gateway can put to him. The fixture brings each on a message.
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, expectCalm, test } from './harness';

const VALUE = 'made-up-7f3a';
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

/** What answers the card: the button of its title is apart. */
const answers = (asked: Locator) => asked.locator('.req-body').getByRole('button');

/** The words of an element that its box cuts. */
const cut = (app: Page) =>
  card(app).evaluate((node) =>
    [...node.querySelectorAll('h2, button, p, pre')]
      .filter((e) => e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1)
      .map((e) => e.textContent),
  );

const SECRETS = [
  { what: 'key', title: 'Civic needs an API key', field: 'Value', receipt: 'Key sent' },
  { what: 'sudo', title: 'Civic needs the sudo password', field: 'Password', receipt: 'Password sent' },
  { what: 'unlock', title: 'Unlock Bitwarden', field: 'Master password', receipt: 'Password sent' },
  { what: 'code', title: 'Civic needs a one-time code', field: 'Code', receipt: 'Code sent' },
];

for (const secret of SECRETS) {
  test(`${secret.what}: a masked field takes the value, and it is nowhere to be read`, async ({ app }) => {
    const asked = await ask(app, secret.what);
    await expect(asked.getByRole('heading')).toHaveText(secret.title);
    const field = asked.getByLabel(secret.field, { exact: true });
    await expect(field).toHaveAttribute('type', 'password');
    const send = asked.getByRole('button', { name: 'Send' });
    await expect(send).toBeDisabled();

    await field.click();
    await app.keyboard.type(VALUE);
    await expect(send).toBeEnabled();
    await app.keyboard.press('Enter');
    await expect(receipt(app)).toContainText(secret.receipt);
    await expect(card(app)).toBeHidden();
    expect(await app.content()).not.toContain(VALUE);
    const stored = await app.evaluate(() => JSON.stringify({ ...localStorage, ...sessionStorage }));
    expect(stored).not.toContain(VALUE);
  });
}

test('Skip goes on without the value', async ({ app }) => {
  const asked = await ask(app, 'key');
  await expect(asked).toContainText('EXAMPLE_API_KEY');
  await expect(asked).toContainText('Saved on the gateway. The bot does not see it.');
  await asked.getByRole('button', { name: 'Skip' }).click();
  await expect(receipt(app)).toContainText('Skipped');
});

test('under a masked field the composer is calm, and its text is queued', async ({ app }) => {
  const asked = await ask(app, 'sudo');
  await expect(asked).toContainText('sudo systemctl restart example.service');
  await expectCalm(app, 'Message Civic');
  await composer(app).click();
  await composer(app).fill('Restart the other one too');
  await composer(app).press('Enter');
  await expect(app.getByRole('group', { name: 'Queued messages' })).toContainText('Restart the other');
  await expect(card(app)).toBeVisible();
});

test('a login is saved when it has a name and a password', async ({ app }) => {
  const asked = await ask(app, 'login');
  await expect(asked).toContainText('https://example.com');
  const save = asked.getByRole('button', { name: 'Save login' });
  await asked.getByLabel('Email or user name').fill('someone@example.com');
  await expect(save).toBeDisabled();
  const password = asked.getByLabel('Password');
  await expect(password).toHaveAttribute('type', 'password');
  await password.click();
  await app.keyboard.type(VALUE);
  await save.click();
  await expect(receipt(app)).toContainText('Login sent');
  expect(await app.content()).not.toContain(VALUE);
});

/** The choices of the card are rows: one under another, as wide as each other. */
async function expectRows(app: Page) {
  // Read at one moment: the sessions column may still slide.
  const [above, below] = await answers(card(app))
    .evaluateAll((all) => all.map((node) => node.getBoundingClientRect().toJSON() as DOMRect));
  expect(below!.top).toBeGreaterThanOrEqual(above!.bottom);
  expect([below!.left, below!.width]).toEqual([above!.left, above!.width]);
}

test('each choice is a row, and a long one wraps', async ({ app }) => {
  const asked = await ask(app, 'long');
  const choices = answers(asked);
  await expect(choices).toHaveCount(2);
  expect(await cut(app)).toEqual([]);
  await expectRows(app);
  await choices.first().click();
  await expect(receipt(app)).toContainText('Answered: A fixed reason');

  await app.getByRole('button', { name: /^Needs you: \d/ }).click();
  await app.getByRole('dialog').getByRole('button', { name: /car inspection/ }).click();
  await expect(card(app)).toContainText('car inspection');
  await expectRows(app);
});

test('a question of many lines leaves room for its choices', async ({ page, site, core }) => {
  const question = 'What do we do with the old export? '.repeat(40);
  await page.routeWebSocket(core, (socket) => {
    socket.connectToServer().onMessage((message) => {
      socket.send(String(message).replaceAll('Which platforms get the change?', question));
    });
  });
  await page.setViewportSize({ width: 720, height: 560 });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  const asked = await ask(page, 'many');
  await expect(composer(page)).toBeInViewport({ ratio: 1 });
  await expect(asked.getByRole('button', { name: 'Send' })).toBeInViewport({ ratio: 1 });
  await expect(asked.getByRole('checkbox', { name: 'Android' })).toBeInViewport({ ratio: 1 });
  // The end of the question is one scroll away, and the sign stays.
  const title = asked.getByRole('heading');
  await title.hover();
  await page.mouse.wheel(0, 3000);
  const left = () => title.evaluate((n) => n.scrollHeight - n.clientHeight - n.scrollTop);
  await expect.poll(left).toBeLessThan(1);
  await expect(asked.getByRole('img', { name: 'Needs you' })).toBeInViewport({ ratio: 1 });
});

test('a card that is too tall scrolls inside itself, to its last choice', async ({ app }) => {
  await app.setViewportSize({ width: 720, height: 560 });
  const asked = await ask(app, 'tall');
  await expect(composer(app)).toBeInViewport({ ratio: 1 });
  await expect(asked.getByRole('heading')).toBeInViewport({ ratio: 1 });
  const last = asked.getByRole('button').last();
  await expect(last).not.toBeInViewport();
  await asked.hover();
  await app.mouse.wheel(0, 3000);
  await expect(last).toBeInViewport({ ratio: 1 });
  await last.click();
  await expect(receipt(app)).toContainText('Answered: Step 9.');
});

test('a tall card gives way to the queue, and the composer stays', async ({ app }) => {
  // The smallest window of the app.
  await app.setViewportSize({ width: 900, height: 600 });
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .locator('.srow', { hasText: 'MER-378' })
    .click();
  await main(app).getByRole('button', { name: 'Stop', exact: true }).click();
  await composer(app).fill('ask tall');
  await composer(app).press('Enter');
  await expect(card(app)).toBeVisible();

  await expect(composer(app)).toBeInViewport({ ratio: 1 });
  await expect(main(app).getByRole('button', { name: 'Resume' })).toBeInViewport({ ratio: 1 });
  await expect(card(app).getByRole('heading')).toBeInViewport({ ratio: 1 });
  const last = card(app).getByRole('button').last();
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeInViewport({ ratio: 1 });
  await expect(composer(app)).toBeInViewport({ ratio: 1 });
});

test('more than one choice goes with Send, and none cannot', async ({ app }) => {
  const asked = await ask(app, 'many');
  const send = asked.getByRole('button', { name: 'Send' });
  await expect(send).toBeDisabled();
  await asked.getByRole('checkbox', { name: 'Android' }).click();
  await asked.getByRole('checkbox', { name: 'Linux' }).click();
  await expect(asked.getByRole('checkbox', { name: 'Android' })).toBeChecked();
  await asked.getByRole('checkbox', { name: 'Android' }).click();
  await asked.getByRole('checkbox', { name: 'macOS' }).click();
  await send.click();
  await expect(receipt(app)).toContainText('Answered: macOS, Linux');
});

test('questions that belong together come one after another', async ({ app }) => {
  const asked = await ask(app, 'three');
  await expect(asked).toContainText('1 of 3');
  await asked.getByRole('button', { name: 'Tuesday' }).click();
  await expect(asked).toContainText('2 of 3');
  await expect(asked.getByRole('heading')).toHaveText('What do I say in the invitation?');
  await composer(app).fill('That we meet at ten');
  await composer(app).press('Enter');
  await expect(asked).toContainText('3 of 3');
  await asked.getByRole('checkbox', { name: 'Juno' }).click();
  await asked.getByRole('button', { name: 'Send' }).click();
  await expect(receipt(app)).toContainText('Answered: Juno');
});

test('an approval offers only what the gateway takes', async ({ app }) => {
  const asked = await ask(app, 'edit');
  await expect(asked.getByRole('heading')).toHaveText('Civic wants to edit a file');
  await expect(asked).toContainText('+ Ask before a release and before a tag.');
  await expect(answers(asked)).toHaveText([/^Allow once/, 'Deny']);
});

test('what cannot be shown says where to answer it, and offers nothing', async ({ app }) => {
  const asked = await ask(app, 'other');
  await expect(asked.getByRole('heading')).toHaveText('Civic is waiting for you');
  await expect(asked).toContainText('Ortzi cannot show this request. Answer it in the official app.');
  await expect(answers(asked)).toHaveCount(0);
});
