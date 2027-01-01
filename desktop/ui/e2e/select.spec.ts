// The words of a conversation can be selected and copied. Controls cannot.
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const main = (app: Page) => app.getByRole('main');
const field = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const selected = (app: Page) => app.evaluate(() => window.getSelection()!.toString());

const session = (app: Page, title: string) =>
  app.getByRole('complementary', { name: 'Sessions' }).locator('.srow', { hasText: title });

/** A real triple click, which selects nothing where selection is off. */
async function selects(app: Page, message: Locator, words: string) {
  await app.evaluate(() => window.getSelection()!.removeAllRanges());
  await message.getByText(words).first().click({ clickCount: 3 });
  expect(await selected(app)).toContain(words);
}

/** A drag from the start of one element to the end of another, then the system's copy. */
async function copy(app: Page, from: Locator, to: Locator) {
  const start = (await from.boundingBox())!;
  const end = (await to.boundingBox())!;
  await app.mouse.move(start.x + 1, start.y + 3);
  await app.mouse.down();
  await app.mouse.move(end.x + end.width - 1, end.y + end.height - 3, { steps: 12 });
  await app.mouse.up();
  await app.keyboard.press('Control+c');
  await field(app).click();
  await app.keyboard.press('Control+v');
  return field(app).inputValue();
}

test('a selection runs over several messages, and the system shortcut copies it', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await session(app, 'MER-378').click();
  const mine = main(app).locator('.bubble', { hasText: 'Keep the old filter parameters' });
  const reply = main(app).locator('.body', { hasText: 'Understood. The old parameters stay' });
  await expect(reply).toBeInViewport();
  // It streams, so it comes in from its start: all in, before he drags over it.
  await expect(reply).toContainText('compares the rows of both paths.');
  await expect(reply.locator('span[style]')).toHaveCount(0);

  const copied = await copy(app, mine, reply.locator('p').last());

  expect(copied).toContain('Keep the old filter parameters working for one release.');
  expect(copied).toContain('GET /api/issues?view=v_41');
  expect(copied).toContain('I added a test that compares the rows of both paths.');
});

test('every kind of message can be selected', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await session(app, 'MER-378').click();
  const transcript = main(app).locator('.scroll');
  await selects(app, transcript, 'Keep the old filter parameters working');
  await selects(app, transcript, 'GET /api/issues?view=v_41');
  await selects(app, transcript, 'I added a test that compares the rows');
  // The menu of a right click, with its Copy, is left to the system.
  const left = await transcript
    .getByText('I added a test that compares the rows')
    .evaluate((node) =>
      node.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })),
    );
  expect(left).toBe(true);

  await session(app, 'MER-377').click();
  await main(app).getByRole('button', { name: 'Allow once' }).click();
  await selects(app, transcript, 'Allowed once');

  await botRow(app, 'Orbit').click();
  const peer = main(app).getByRole('button', { name: 'Message from Juno' });
  await expect(async () => {
    await transcript.evaluate((node) => (node.scrollTop = 0));
    await expect(peer).toBeInViewport({ timeout: 200 });
  }).toPass();
  await peer.click();
  await selects(app, transcript, 'The car inspection is on the 12th.');
});

test('select all takes the words and leaves the controls out', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await session(app, 'MER-378').click();
  await expect(main(app).getByText('I added a test that compares')).toBeVisible();

  await app.keyboard.press('Control+a');
  const all = await selected(app);

  expect(all).toContain('I added a test that compares the rows of both paths.');
  // A row of the sessions column, a button of the bots column and the composer's model chip.
  expect(all).not.toContain('MER-377');
  expect(all).not.toContain('Search');
  expect(all).not.toContain('Opus');
});
