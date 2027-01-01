// A message that did not go, and the limits of one message. The fixture core does not take a
// message that begins with "unsent" the first time.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const main = (app: Page) => app.getByRole('main');
const field = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const files = (app: Page) => main(app).getByRole('list', { name: 'Attached files' });
const items = (app: Page) => files(app).getByRole('listitem');
const button = (app: Page, name: string) => main(app).getByRole('button', { name, exact: true });
const why = (app: Page) => main(app).locator('.sent-why');
const his = (app: Page, text: string) => main(app).locator('.row.me', { hasText: text });
const words = (name: string) => ({ name, mimeType: 'text/plain', buffer: Buffer.from('notes') });

async function openIdle(app: Page) {
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-366/ })
    .click();
  await expect(main(app).getByRole('heading', { level: 1 })).toContainText('MER-366');
}

async function pick(app: Page, chosen: ReturnType<typeof words>[]) {
  const chooser = app.waitForEvent('filechooser');
  await button(app, 'Attach a file').click();
  await (await chooser).setFiles(chosen);
}

async function say(app: Page, text: string) {
  await field(app).fill(text);
  await field(app).press('Enter');
}

test('a message that did not go says why under its bubble, and goes with "Send again"', async ({
  app,
}) => {
  await openIdle(app);
  await say(app, 'unsent, try me');

  await expect(why(app)).toHaveText('Not sent · Hermes is restarting');
  const under = (await why(app).boundingBox())!;
  const bubble = (await his(app, 'unsent, try me').locator('.bubble').boundingBox())!;
  expect(under.y).toBeGreaterThanOrEqual(bubble.y + bubble.height);
  await expect(button(app, 'Edit')).toHaveCount(0);

  await button(app, 'Send again').click();

  await expect(why(app)).toHaveCount(0);
  await expect(his(app, 'unsent, try me')).toHaveCount(1);
});

test('"Discard" takes the message away', async ({ app }) => {
  await openIdle(app);
  await say(app, 'unsent, never mind');

  await button(app, 'Discard').click();

  await expect(main(app)).not.toContainText('unsent, never mind');
});

test('"Edit" puts the text and the files back, after what is typed', async ({ app }) => {
  await openIdle(app);
  await pick(app, [words('notes.txt')]);
  await say(app, 'unsent with a file');
  await expect(why(app)).toContainText('Not sent');
  await field(app).fill('First this.');

  await button(app, 'Edit').click();

  await expect(field(app)).toHaveValue('First this.\nunsent with a file');
  await expect(items(app)).toHaveCount(1);
  await expect(items(app)).toContainText('notes.txt');
  await expect(main(app).locator('.row.me', { hasText: 'unsent with a file' })).toHaveCount(0);
});

test('"Edit" does not pass 10 files, and the message stays', async ({ app }) => {
  await openIdle(app);
  await pick(app, [words('notes.txt')]);
  await say(app, 'unsent with a file');
  await expect(why(app)).toContainText('Not sent');
  await pick(app, Array.from({ length: 10 }, (_, i) => words(`${i}.txt`)));
  await expect(items(app)).toHaveCount(10);

  await button(app, 'Edit').click();

  await expect(app.getByText('A message takes at most 10 files')).toBeVisible();
  await expect(items(app)).toHaveCount(10);
  await expect(why(app)).toContainText('Not sent');
});

test('an eleventh file is not taken, and one line says why', async ({ app }) => {
  await openIdle(app);

  await pick(app, Array.from({ length: 11 }, (_, i) => words(`${i}.txt`)));

  await expect(items(app)).toHaveCount(10);
  await expect(main(app).getByRole('status')).toHaveText('A message takes at most 10 files');
  await expect(button(app, 'Send')).toBeEnabled();
});

test('a picture over 25 MB is not taken', async ({ app }) => {
  await openIdle(app);
  const dataTransfer = await app.evaluateHandle(() => {
    const data = new DataTransfer();
    const bytes = new Uint8Array(25 * 1024 * 1024 + 1);
    data.items.add(new File([bytes], 'wall.png', { type: 'image/png' }));
    return data;
  });

  await main(app).dispatchEvent('drop', { dataTransfer });

  await expect(main(app).getByRole('status')).toHaveText('wall.png is larger than 25 MB');
  await expect(files(app)).toHaveCount(0);
});
