// Messages between bots. The fixture has one, and the reply to it, at the top of Orbit's bot chat.
import type { Page } from '@playwright/test';
import type { Item, Push } from '../src/core/types';
import { botRow, expect, test } from './harness';

const MESSAGE = 'The car inspection is on the 12th.';
const ANSWER = 'Yes. I moved it to 15:00.';

const main = (app: Page) => app.getByRole('main');
const line = (app: Page) => main(app).getByRole('button', { name: 'Message from Juno' });
const message = (app: Page) => main(app).getByText(MESSAGE);

/** Orbit's bot chat, at its top: it opens further down, and the fixture's two are up there. */
async function toTop(app: Page) {
  await botRow(app, 'Orbit').click();
  await expect(main(app).getByRole('heading', { level: 1 })).toHaveText('Orbit');
  const scroller = main(app).locator('.scroll');
  await expect(async () => {
    await scroller.evaluate((node) => (node.scrollTop = 0));
    await expect(line(app)).toBeInViewport({ timeout: 200 });
  }).toPass();
}

test('a message from another bot is one line that opens in place and closes', async ({ app }) => {
  await toTop(app);
  await expect(line(app)).toHaveAttribute('aria-expanded', 'false');
  await expect(message(app)).toHaveCount(0);

  await line(app).click();
  await expect(line(app)).toHaveAttribute('aria-expanded', 'true');
  await expect(message(app)).toBeVisible();
  // Under the line, and not as words of his.
  expect((await message(app).boundingBox())!.y).toBeGreaterThan(
    (await line(app).boundingBox())!.y,
  );
  await expect(main(app).locator('.bubble', { hasText: MESSAGE })).toHaveCount(0);

  await line(app).click();
  await expect(line(app)).toHaveAttribute('aria-expanded', 'false');
  await expect(message(app)).toHaveCount(0);
});

test('a reply to another bot says so above it, and shows whole', async ({ app }) => {
  await toTop(app);
  const said = main(app).getByText('Replied to Juno');
  const reply = main(app).getByText(ANSWER);
  await expect(reply).toBeVisible();
  await expect(said).toHaveCount(1);
  expect((await said.boundingBox())!.y).toBeLessThan((await reply.boundingBox())!.y);
});

const reply = (id: string, markdown: string): Item => ({
  id,
  timeMs: 0,
  body: { type: 'reply', markdown, streaming: false, to: null, parts: [] },
});

// The fixture's line is far from the newest message, so the test hands the page one near it.
test('a line that opens at the newest message stays where it is, however long it is', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const long = Array.from({ length: 40 }, (_, i) => `Paragraph ${i} of the message.`).join('\n\n');
  await page.routeWebSocket(core, (socket) => {
    socket.connectToServer().onMessage((message) => {
      const sent = JSON.parse(String(message)) as Push;
      if (!('event' in sent) || sent.event !== 'conversation') return socket.send(message);
      const before = Array.from({ length: 30 }, (_, i) => reply(`r${i}`, `Short reply ${i}.`));
      const peer: Item = {
        id: 'peer',
        timeMs: 0,
        body: { type: 'peer', from: 'Juno', markdown: long, parts: [] },
      };
      const items = [...before, peer, reply('last', 'Noted.')];
      socket.send(
        JSON.stringify({ ...sent, payload: { ...sent.payload, items, firstNewItemId: null } }),
      );
    });
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await expect(line(page)).toBeInViewport();
  const box = (await line(page).boundingBox())!;

  // The mouse itself: `click` on a locator may scroll the view first.
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await expect(main(page).getByText('Paragraph 0 of the message.')).toBeInViewport();
  expect((await line(page).boundingBox())!.y).toBeCloseTo(box.y, 0);
  // He is no longer at the newest message, and can go back to it.
  await expect(main(page).getByRole('button', { name: 'Go to bottom' })).toBeVisible();
});
