// A turn that failed. In the fixture core, the turn of a message whose first word is "fail" does,
// after a part of its reply when the second is "halfway".
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const SAID = 'HTTP 429: The usage limit has been reached.';
const LINE = /^Failed · ChatGPT or Codex Subscription has no quota left · resets (\w{3} )?\d\d:\d\d$/;

const main = (app: Page) => app.getByRole('main');
const line = (app: Page) => main(app).getByRole('button', { name: LINE });
const said = (app: Page) => main(app).getByText(SAID);

async function ask(app: Page, text: string) {
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-366/ })
    .click();
  await expect(main(app).getByRole('heading', { level: 1 })).toContainText('MER-366');
  const field = main(app).getByRole('textbox', { name: 'Message' });
  await field.fill(text);
  await field.press('Enter');
}

test('a turn that failed leaves one line where the reply would be, which opens to what the provider said', async ({
  app,
}) => {
  await ask(app, 'fail');

  await expect(line(app)).toBeVisible();
  await expect(said(app)).toHaveCount(0);
  // On the bot's side: it starts where the replies do, far from the end of his bubble.
  const his = (await main(app).locator('.row.me', { hasText: 'fail' }).last().boundingBox())!;
  const under = (await line(app).boundingBox())!;
  expect(under.y).toBeGreaterThanOrEqual(his.y + his.height);
  expect(under.x - his.x).toBeLessThan(20);
  await expect(line(app).locator('.failed-bad')).toHaveCSS('color', 'rgb(196, 58, 31)');

  await line(app).click();
  // The line is the last of the chat: what it opens must not stay under the composer.
  await expect(said(app)).toBeInViewport({ ratio: 1 });
  await expect(line(app)).toHaveAttribute('aria-expanded', 'true');

  await line(app).click();
  await expect(said(app)).toHaveCount(0);
});

test('after a part of a reply the line follows that text', async ({ app }) => {
  await ask(app, 'fail halfway');

  await expect(line(app)).toBeVisible();
  const part = main(app).locator('.row.bot', { hasText: 'I read the notes first' }).last();
  const above = (await part.boundingBox())!;
  expect((await line(app).boundingBox())!.y).toBeGreaterThanOrEqual(above.y + above.height);
});

test('a long line stays inside a narrow window', async ({ app }) => {
  await app.setViewportSize({ width: 760, height: 700 });
  await ask(app, 'fail');

  await expect(line(app)).toBeVisible();
  const chat = (await main(app).boundingBox())!;
  const box = (await line(app).boundingBox())!;
  expect(box.x + box.width).toBeLessThanOrEqual(chat.x + chat.width);
});
