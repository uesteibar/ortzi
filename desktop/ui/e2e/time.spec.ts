// Where the time that a hover uncovers stands on a message that is longer than the view. The
// fixture's messages are short, so the test stands between the core and the page and hands it long
// ones.
import type { Locator, Page } from '@playwright/test';
import type { Conversation, Item, Push } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

/** Between the time and an edge of what he sees, as the design has it. */
const GAP = 8;

const lines = (name: string) =>
  Array.from({ length: 70 }, (_, i) => `${name} line ${i + 1}.`).join('\n\n');

const reply = (id: string, markdown: string): Item => ({
  id,
  timeMs: 0,
  body: { type: 'reply', markdown, streaming: false, to: null, parts: [] },
});

const own = (id: string, text: string): Item => ({
  id,
  timeMs: 0,
  body: { type: 'user', text, steer: false, voiceSeconds: null, files: [], notSent: null },
});

const ITEMS = [
  // Room to scroll his long message to the middle of the view.
  reply('earlier', lines('Earlier')),
  own('asked-long', lines('Asked')),
  reply('answered-long', lines('Answered')),
  own('asked', 'A short question.'),
  reply('answered', 'A short answer.'),
];

const test = base.extend<{ chat: Page }>({
  chat: async ({ page, site, core, problems }, use) => {
    void problems;
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      server.onMessage((message) => {
        const sent = JSON.parse(String(message)) as Push;
        if (!('event' in sent) || sent.event !== 'conversation') return socket.send(message);
        const held: Conversation = sent.payload;
        socket.send(JSON.stringify({ ...sent, payload: { ...held, items: ITEMS } }));
      });
    });
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await botRow(page, 'Orbit').click();
    await expect(page.getByRole('main').getByText('A short answer.')).toBeVisible();
    await use(page);
  },
});

const view = (page: Page) => page.getByRole('main').locator('.scroll');
const row = (page: Page, words: string) =>
  page.getByRole('main').locator('.row').filter({ hasText: words });

const box = (locator: Locator) =>
  locator.evaluate((n) => {
    const r = n.getBoundingClientRect();
    return { top: r.top, bottom: r.bottom, left: r.left, right: r.right, height: r.height };
  });

/** Where the words of the time are: its box without its padding. */
const time = (of: Locator) =>
  of.locator('.at').evaluate((n) => {
    const r = n.getBoundingClientRect();
    const { paddingTop, paddingBottom } = getComputedStyle(n);
    const top = r.top + parseFloat(paddingTop);
    const bottom = r.bottom - parseFloat(paddingBottom);
    return { top, bottom, left: r.left, right: r.right, height: bottom - top };
  });

/** Scrolls until `edge` of the row is `at` under the upper edge of the view. */
async function scroll(page: Page, of: Locator, edge: 'top' | 'bottom', at: number) {
  await expect(async () => {
    const off = (await box(of))[edge] - (await box(view(page))).top - at;
    await view(page).evaluate((n, by) => (n.scrollTop += by), off);
    expect(Math.abs(off)).toBeLessThan(1);
  }).toPass();
}

/** Rests the pointer on the part of the row that is in view, and gives the time once it shows. */
async function hover(page: Page, of: Locator) {
  const seen = await box(view(page));
  const all = await box(of);
  const y = (Math.max(seen.top, all.top) + Math.min(seen.bottom, all.bottom)) / 2;
  await page.mouse.move((all.left + all.right) / 2, y);
  await expect(of.locator('.at')).toHaveCSS('opacity', '1');
}

const near = (actual: number, expected: number) => expect(Math.abs(actual - expected)).toBeLessThan(1);

const timeAt = (of: Locator, y: () => Promise<number>, side: 'top' | 'bottom' = 'top') =>
  expect(async () => near((await time(of))[side], await y())).toPass({ timeout: 2000 });

/** The usual spot: a reply's top line, and the middle of what he wrote. */
const onTop = (of: Locator) => timeAt(of, async () => (await box(of)).top + 4);
const inMiddle = (of: Locator) =>
  expect(async () => {
    const [all, at] = [await box(of), await time(of)];
    near(at.top + at.height / 2, all.top + all.height / 2);
  }).toPass({ timeout: 2000 });

const underUpperEdge = (page: Page, of: Locator) =>
  timeAt(of, async () => (await box(view(page))).top + GAP);

test('on a message that is all in view the time stands as always', async ({ chat }) => {
  const answered = row(chat, 'A short answer.');
  await hover(chat, answered);
  await onTop(answered);
  const asked = row(chat, 'A short question.');
  await hover(chat, asked);
  await inMiddle(asked);
});

test('on a long reply the time stands in what he sees, also after a scroll', async ({ chat }) => {
  const answered = row(chat, 'Answered line 1.');
  // At the end of the chat its upper part is above the view.
  await hover(chat, answered);
  await underUpperEdge(chat, answered);

  // The wheel scrolls under the pointer, which rests: both ends are out of view.
  await chat.mouse.wheel(0, -600);
  await expect.poll(async () => (await box(answered)).bottom).toBeGreaterThan(800);
  await underUpperEdge(chat, answered);

  // Its lower part is below the view: the usual spot is in view.
  await scroll(chat, answered, 'top', 200);
  await hover(chat, answered);
  await onTop(answered);
});

test('on his long message the time comes to the edge nearest its middle', async ({ chat }) => {
  const asked = row(chat, 'Asked line 1.');
  const seen = (await box(view(chat))).height;

  // Its start, with the middle far down.
  await scroll(chat, asked, 'top', seen / 2);
  await hover(chat, asked);
  await timeAt(asked, async () => (await box(view(chat))).bottom - GAP, 'bottom');

  // Its end, with the middle far up.
  await scroll(chat, asked, 'bottom', seen / 2);
  await hover(chat, asked);
  await underUpperEdge(chat, asked);

  // Both ends out of view with the middle in it: as always.
  await scroll(chat, asked, 'top', (seen - (await box(asked)).height) / 2);
  await hover(chat, asked);
  await inMiddle(asked);
});

test('the time is not under the find bar', async ({ chat }) => {
  const answered = row(chat, 'Answered line 1.');
  await chat.keyboard.press('Control+f');
  const bar = chat.getByRole('search', { name: 'Find in this chat' });
  await expect(bar).toBeVisible();
  await hover(chat, answered);
  const under = await box(bar);
  const at = await time(answered);
  // The reply's time is in the bar's column.
  expect(at.right).toBeGreaterThan(under.left);
  await timeAt(answered, async () => under.bottom + GAP);
});

test('the time leaves the place where the skills list opens under a resting pointer', async ({ chat }) => {
  const asked = row(chat, 'Asked line 1.');
  const seen = (await box(view(chat))).height;
  // Its start, with the middle far down: the time stands at the lower edge.
  await scroll(chat, asked, 'top', seen / 4);
  await hover(chat, asked);
  await timeAt(asked, async () => (await box(view(chat))).bottom - GAP, 'bottom');

  // The list grows into place. Slowly here, and with the pointer above where it opens, so that
  // nothing but its own end can place the time then.
  await chat.addStyleTag({ content: '.slash { animation-duration: 600ms !important; }' });
  const over = await box(asked);
  await chat.mouse.move((over.left + over.right) / 2, over.top + 20);
  await expect(asked.locator('.at')).toHaveCSS('opacity', '1');
  await chat.getByRole('main').getByRole('textbox').focus();
  await chat.keyboard.type('/');
  const list = chat.getByRole('listbox', { name: 'Skills' });
  await expect(list).toBeVisible();
  await timeAt(asked, async () => (await box(list)).top - GAP, 'bottom');

  await chat.keyboard.press('Backspace');
  await expect(list).toBeHidden();
  await timeAt(asked, async () => (await box(view(chat))).bottom - GAP, 'bottom');
});

test('the time is not under go to bottom', async ({ chat }) => {
  // A narrow window brings the time of a reply to the column's edge, where the button floats.
  await chat.setViewportSize({ width: 900, height: 700 });
  const answered = row(chat, 'Answered line 1.');
  const button = chat.getByRole('main').locator('.down button');
  const seen = (await box(view(chat))).height;
  // The button's 32px stand 8px over the end of the view: the top line of the reply reaches into it,
  // and still fits over it.
  const tall = (await time(answered)).height;
  await scroll(chat, answered, 'top', seen - 40 - tall - 2);
  await expect(button).toBeVisible();
  await hover(chat, answered);
  const over = await box(button);
  expect((await time(answered)).right).toBeGreaterThan(over.left);
  await expect(async () => {
    const at = await time(answered);
    expect(at.bottom).toBeLessThanOrEqual(over.top + 0.5);
    expect(at.top).toBeGreaterThanOrEqual((await box(answered)).top - 0.5);
  }).toPass({ timeout: 2000 });
});
