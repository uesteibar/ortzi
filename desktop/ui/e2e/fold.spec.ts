// A press on the title of a card folds it to one line, so that he reads the chat.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';
import { settled } from './moving';

const main = (app: Page) => app.getByRole('main');
const card = (app: Page) => main(app).getByRole('group', { name: /waiting for you$/ });
const title = (app: Page) => card(app).getByRole('heading').getByRole('button');
const composer = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const receipts = (app: Page) => main(app).locator('.row.receipt');
const cardHeight = (app: Page) => card(app).evaluate((n) => n.getBoundingClientRect().height);

/** Padding, and one line of title. */
const FOLDED = 46;

async function ask(app: Page, what: string) {
  await composer(app).fill(`ask ${what}`);
  await composer(app).press('Enter');
  await expect(card(app)).toBeVisible();
}

async function askCivic(app: Page, what: string) {
  await botRow(app, 'Civic').click();
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Civic');
  await ask(app, what);
}

async function fold(app: Page) {
  await title(app).click();
  await expect(title(app)).toHaveAttribute('aria-expanded', 'false');
  await expect.poll(() => cardHeight(app)).toBe(FOLDED);
}

async function unfold(app: Page) {
  await title(app).click();
  await expect(title(app)).toHaveAttribute('aria-expanded', 'true');
}

for (const what of ['key', 'sudo', 'unlock', 'code', 'login', 'long', 'tall', 'many', 'three', 'edit', 'other']) {
  test(`the ${what} card folds to one line with no action`, async ({ app }) => {
    await askCivic(app, what);
    await expect(title(app)).toHaveAttribute('aria-expanded', 'true');
    await fold(app);
    // The title row alone: nothing else of the card is there for him or a screen reader.
    await expect(card(app).getByRole('button')).toHaveCount(1);
    await expect(card(app).locator('input:visible')).toHaveCount(0);
    await expect(card(app)).toContainText('Waiting');
    await expect(card(app).locator('.mk')).toBeVisible();
    await unfold(app);
    await expect.poll(() => cardHeight(app)).toBeGreaterThan(FOLDED);
  });
}

test('a press anywhere on the title row folds the card', async ({ app }) => {
  await askCivic(app, 'edit');
  await card(app).getByText(/Waiting/).click();
  await expect(title(app)).toHaveAttribute('aria-expanded', 'false');
  await card(app).locator('.mk').click();
  await expect(title(app)).toHaveAttribute('aria-expanded', 'true');
});

test('a fold leaves the cursor in the composer', async ({ app }) => {
  await askCivic(app, 'edit');
  await composer(app).fill('half a message');
  await fold(app);
  await expect(composer(app)).toBeFocused();
  await unfold(app);
  await expect(composer(app)).toBeFocused();
});

test('no key of the card does what he cannot see', async ({ app }) => {
  await askCivic(app, 'edit');
  await fold(app);
  const before = await receipts(app).count();
  await composer(app).click();
  await app.keyboard.press('Control+Enter');
  await app.keyboard.press('Meta+Enter');
  await composer(app).blur();
  await app.keyboard.press('a');
  await app.keyboard.press('x');
  await unfold(app);
  await expect(receipts(app)).toHaveCount(before);
  // Open again, its key is back.
  await app.keyboard.press('Control+Enter');
  await expect(receipts(app).last()).toContainText('Allowed once');
});

test('the digits and W do nothing to a folded question', async ({ app }) => {
  await askCivic(app, 'long');
  await fold(app);
  await composer(app).blur();
  const before = await receipts(app).count();
  await app.keyboard.press('1');
  await app.keyboard.press('w');
  await expect(composer(app)).not.toBeFocused();
  await unfold(app);
  await expect(receipts(app)).toHaveCount(before);
});

test('ticks and typed words are there when it opens again', async ({ app }) => {
  await askCivic(app, 'many');
  await card(app).getByRole('checkbox', { name: 'macOS' }).click();
  await fold(app);
  await unfold(app);
  await expect(card(app).getByRole('checkbox', { name: 'macOS' })).toBeChecked();
  await botRow(app, 'Orbit').click();
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Orbit');
  await ask(app, 'login');
  await card(app).getByLabel('Email or user name').fill('someone@example.com');
  await card(app).getByLabel('Password').fill('made-up-7f3a');
  await fold(app);
  await unfold(app);
  await expect(card(app).getByLabel('Email or user name')).toHaveValue('someone@example.com');
  await expect(card(app).getByLabel('Password')).toHaveValue('made-up-7f3a');
});

test('it stays folded until it is answered, and the composer answers a question', async ({ app }) => {
  await askCivic(app, 'three');
  await fold(app);
  await botRow(app, 'Orbit').click();
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Orbit');
  await botRow(app, 'Civic').click();
  await expect(title(app)).toHaveAttribute('aria-expanded', 'false');

  await composer(app).fill('Friday');
  await composer(app).press('Enter');
  await expect(receipts(app).last()).toContainText('Answered: Friday');
  await expect(card(app).getByRole('heading')).toHaveText('What do I say in the invitation?');
  await expect(title(app)).toHaveAttribute('aria-expanded', 'true');
});

test('a folded card that asks for a value takes no key and no focus', async ({ app }) => {
  await askCivic(app, 'key');
  const field = card(app).getByLabel('Value', { exact: true });
  await expect(field).toBeFocused();
  await fold(app);
  await expect(field).not.toBeFocused();
  await expect(composer(app)).not.toBeFocused();
  await app.keyboard.type('abc');

  // Back in the chat, nothing but he himself puts the cursor in the composer.
  await botRow(app, 'Orbit').click();
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Orbit');
  await botRow(app, 'Civic').click();
  await expect(title(app)).toHaveAttribute('aria-expanded', 'false');
  await expect(composer(app)).not.toBeFocused();
  await composer(app).click();
  await expect(composer(app)).toBeFocused();

  // With nothing in the composer, the card that he opens has the cursor.
  await unfold(app);
  await expect(field).toBeFocused();
  await expect(field).toHaveValue('');
});

test('the chat stays at its end, and else what he reads does not move', async ({ app }) => {
  await botRow(app, 'Sentinel').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /Home server migration log/ })
    .click();
  await expect(main(app).getByRole('heading', { name: /Home server migration log/ })).toBeVisible();
  const view = main(app).locator('.scroll');
  const below = () => view.evaluate((n) => Math.round(n.scrollHeight - n.scrollTop - n.clientHeight));
  const height = () => view.evaluate((n) => n.clientHeight);
  await expect.poll(below).toBeLessThan(2);
  await ask(app, 'edit');
  await expect.poll(below).toBeLessThan(2);

  // Once the card has made its room.
  await settled(app);
  const open = await height();
  await fold(app);
  expect(await height()).toBeGreaterThan(open);
  await expect.poll(below).toBeLessThan(2);
  await unfold(app);
  await expect.poll(height).toBe(open);
  await expect.poll(below).toBeLessThan(2);

  await app.keyboard.press('PageUp');
  await expect.poll(below).toBeGreaterThan(open / 2);
  await app.waitForTimeout(200);
  const top = () => view.evaluate((n) => Math.round(n.scrollTop));
  const stood = await top();
  await fold(app);
  expect(await top()).toBe(stood);
  await unfold(app);
  await expect.poll(height).toBe(open);
  expect(await top()).toBe(stood);
});

test('in a low window the folded card leaves the composer whole', async ({ app }) => {
  await askCivic(app, 'tall');
  await app.setViewportSize({ width: 1100, height: 420 });
  await fold(app);
  await expect(composer(app)).toBeInViewport({ ratio: 1 });
});

test.describe('with reduced motion', () => {
  test.use({ contextOptions: { reducedMotion: 'reduce' } });

  test('the card folds at once', async ({ app }) => {
    await askCivic(app, 'edit');
    const height = app.evaluate(
      () =>
        new Promise<number>((done) => {
          const req = document.querySelector('.req')!;
          // The first frame after the card is told that it is folded.
          new MutationObserver(() =>
            requestAnimationFrame(() => done(req.getBoundingClientRect().height)),
          ).observe(req, { attributeFilter: ['data-folded'] });
          req.querySelector('button')!.click();
        }),
    );
    expect(await height).toBe(FOLDED);
  });
});
