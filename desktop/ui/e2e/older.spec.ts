// A conversation opens with its newest rows, or at the first reply that he has not seen, and older
// rows come as he nears the top. The long conversation of the fixture does the second part; for the
// first, the test names a reply as unread.
import type { Page } from '@playwright/test';
import type { Conversation, Item, Push } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

/** The fixture's long conversation: 2,000 rows, 40 of them at first, then 100 more per call. */
const LONG = { rows: 2000, first: 40, page: 100 };
const LOADING = 'Loading earlier messages…';

const reply = (id: string, markdown: string): Item => ({
  id,
  timeMs: 0,
  body: { type: 'reply', markdown, streaming: false, to: null, parts: [] },
});

const TALL = Array.from({ length: 30 }, (_, i) => `Paragraph ${i} of a long reply.`).join('\n\n');

interface Wire {
  /** How often the page asked for older rows. */
  asked: number;
  /** The kinds of the changes that the core sent. */
  changes: string[];
  /** Keeps back what the core says, until `release`. */
  hold(): void;
  release(): void;
  /** What the page gets for a snapshot: itself, or with more to it. */
  shape(held: Conversation): Push[];
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({ page, site, core, problems }, use) => {
    void problems;
    let held: string[] | null = null;
    let send: (message: string) => void = () => {};
    const wire: Wire = {
      asked: 0,
      changes: [],
      hold: () => void (held = []),
      release() {
        for (const message of held ?? []) send(message);
        held = null;
      },
      shape: (conversation) => [{ event: 'conversation', payload: conversation }],
    };
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      send = (message) => socket.send(message);
      socket.onMessage((message) => {
        if (String(message).includes('"method":"loadOlder"')) wire.asked++;
        server.send(message);
      });
      server.onMessage((message) => {
        const text = String(message);
        const sent = JSON.parse(text) as Push;
        if ('event' in sent && sent.event === 'patch') wire.changes.push(sent.payload.change.type);
        if (held) return void held.push(text);
        if (!('event' in sent) || sent.event !== 'conversation') return send(text);
        for (const push of wire.shape(sent.payload)) send(JSON.stringify(push));
      });
    });
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await expect(botRow(page, 'Orbit')).toBeVisible();
    await use(wire);
  },
});

const main = (page: Page) => page.getByRole('main');
const view = (page: Page) => main(page).locator('.scroll');
const loading = (page: Page) => main(page).getByText(LOADING);
const sessions = (page: Page) => page.getByRole('complementary', { name: 'Sessions' });
const below = (page: Page) =>
  view(page).evaluate((n) => Math.round(n.scrollHeight - n.scrollTop - n.clientHeight));
/** The place of the last message among all of them: one less than how many there are. */
const lastIndex = (page: Page) =>
  main(page)
    .locator('.slot')
    .evaluateAll((slots) => Math.max(...slots.map((s) => Number((s as HTMLElement).dataset.item ?? 0))));

async function openLong(page: Page) {
  await botRow(page, 'Sentinel').click();
  await sessions(page)
    .getByRole('button', { name: /Home server migration log/ })
    .click();
  await expect(main(page).getByRole('heading', { name: /Home server migration log/ })).toBeVisible();
  await expect.poll(() => below(page)).toBeLessThan(2);
}

/** Marks the first row that starts in view. */
const mark = (page: Page) =>
  view(page).evaluate((n) => {
    const top = n.getBoundingClientRect().top;
    const rows = [...n.querySelectorAll<HTMLElement>('.slot')]
      .map((row) => ({ row, at: row.getBoundingClientRect().top - top }))
      .filter((row) => row.at >= 0)
      .sort((a, b) => a.at - b.at);
    rows[0]!.row.dataset.marked = 'yes';
  });

/** From now on, where the marked row stood in every painted frame. */
const watchMarked = (page: Page) =>
  view(page).evaluate((n) => {
    const stood: number[] = [];
    (window as unknown as { stood_: number[] }).stood_ = stood;
    const look = () => {
      const row = n.querySelector('.slot[data-marked]');
      stood.push(row ? row.getBoundingClientRect().top - n.getBoundingClientRect().top : NaN);
      requestAnimationFrame(() => setTimeout(look));
    };
    look();
  });
const stoodAt = (page: Page) =>
  page.evaluate(() => (window as unknown as { stood_: number[] }).stood_);

for (const [where, screens] of [
  ['two screens from the top', 1.5],
  ['at the very top', 0],
] as const) {
  test(`older rows come as one change, and what he reads stays put, ${where}`, async ({
    page,
    wire,
  }) => {
    await openLong(page);
    expect(await lastIndex(page)).toBe(LONG.first - 1);
    expect(wire.asked).toBe(0);

    wire.hold();
    await view(page).evaluate((n, screens) => void (n.scrollTop = n.clientHeight * screens), screens);
    await expect(loading(page)).toBeAttached();
    if (!screens) await expect(loading(page)).toBeInViewport();
    // More of a scroll asks no second time.
    await view(page).evaluate((n) => void (n.scrollTop += 40));
    await view(page).evaluate((n) => void (n.scrollTop -= 40));
    await page.waitForTimeout(100);
    expect(wire.asked).toBe(1);

    await mark(page);
    await watchMarked(page);
    await expect.poll(async () => (await stoodAt(page)).length).toBeGreaterThan(2);
    wire.release();
    await expect.poll(() => lastIndex(page)).toBeGreaterThanOrEqual(LONG.page);
    await expect(loading(page)).toHaveCount(0);
    await page.waitForTimeout(200);

    const stood = await stoodAt(page);
    expect(stood.filter((at) => !(Math.abs(at - stood[0]!) <= 1))).toEqual([]);
    expect(wire.changes).toEqual(['itemsInserted']);
    expect(wire.asked).toBe(1);
    // The rows are above him now, and he can go on up into them.
    const above = await view(page).evaluate((n) => n.scrollTop);
    expect(above).toBeGreaterThan(2000);
  });
}

test('it stops at the top of the conversation', async ({ page, wire }) => {
  await openLong(page);
  const calls = Math.ceil((LONG.rows - LONG.first) / LONG.page);
  for (let call = 1; call <= calls; call++) {
    await view(page).evaluate((n) => void (n.scrollTop = 0));
    await expect.poll(() => wire.asked).toBe(call);
    await expect.poll(() => view(page).evaluate((n) => n.scrollTop)).toBeGreaterThan(0);
  }
  await view(page).evaluate((n) => void (n.scrollTop = 0));
  await expect(main(page).locator('.slot[data-item="0"]')).toContainText(
    'What is next on the list?',
  );
  await expect(main(page).locator('.slot[data-item="0"]')).toBeInViewport();
  await expect(loading(page)).toHaveCount(0);
  await page.waitForTimeout(100);
  expect(wire.asked).toBe(calls);
});

const UNREAD = 'unread';

/** Rows, then an unread reply of this text, then a receipt below it. */
const withUnread = (held: Conversation, markdown: string): Conversation => ({
  ...held,
  firstNewItemId: UNREAD,
  items: [
    ...Array.from({ length: 30 }, (_, i) => reply(`old-${i}`, `Short reply ${i}.`)),
    reply(UNREAD, markdown),
    { id: 'after', timeMs: 0, body: { type: 'receipt', text: 'Ran 2 commands' } },
  ],
});

/** How far below the top of the view the unread reply's row starts, in every painted frame. */
const watchUnread = (page: Page) =>
  page.evaluate(() => {
    const frames: number[] = [];
    (window as unknown as { frames_: number[] }).frames_ = frames;
    const look = () => {
      const n = document.querySelector('main .scroll');
      const row = n?.querySelector('.newline')?.closest('.slot');
      // Not the frames of the conversation that was on screen before.
      const there = document.querySelector('main .chead')?.textContent?.includes('MER-366');
      if (there && n?.querySelector('.slot'))
        frames.push(row ? row.getBoundingClientRect().top - n.getBoundingClientRect().top : NaN);
      requestAnimationFrame(() => setTimeout(look));
    };
    look();
  });
const framesSeen = (page: Page) =>
  page.evaluate(() => (window as unknown as { frames_: number[] }).frames_);

/** An idle session of the fixture, with what the test makes of it. */
async function openShaped(page: Page) {
  await botRow(page, 'Orbit').click();
  await sessions(page)
    .getByRole('button', { name: /MER-366/ })
    .click();
  await expect(main(page).getByRole('heading', { name: /MER-366/ })).toBeVisible();
}

for (const late of [false, true]) {
  test(`an unread reply opens at its start, ${late ? 'rows that follow as a page' : 'rows at once'}`, async ({
    page,
    wire,
  }) => {
    wire.shape = (held) => {
      const full = withUnread(held, TALL);
      if (held.kind !== 'session') return [{ event: 'conversation', payload: held }];
      if (!late) return [{ event: 'conversation', payload: full }];
      // As from a gateway that has not read the rows yet: none, then all of them as one change.
      return [
        { event: 'conversation', payload: { ...full, items: [] } },
        {
          event: 'patch',
          payload: {
            conversationId: held.id,
            revision: held.revision + 1,
            change: { type: 'itemsInserted', items: full.items, beforeItemId: null },
          },
        },
      ];
    };
    await watchUnread(page);
    await openShaped(page);
    await expect(main(page).getByText('Paragraph 0 of a long reply.')).toBeInViewport();
    await page.waitForTimeout(200);

    const frames = await framesSeen(page);
    // One place in every painted frame, just under the top of the view.
    expect(frames.length).toBeGreaterThan(3);
    expect(frames[0]).toBeGreaterThanOrEqual(0);
    expect(frames[0]).toBeLessThan(30);
    expect(frames.filter((at) => !(Math.abs(at - frames[0]!) <= 1))).toEqual([]);
    expect(await below(page)).toBeGreaterThan(200);
  });
}

test('an unread reply that is in the last screen anyway opens at the newest message', async ({
  page,
  wire,
}) => {
  wire.shape = (held) => [
    {
      event: 'conversation',
      payload: held.kind === 'session' ? withUnread(held, 'A short answer.') : held,
    },
  ];
  await openShaped(page);
  await expect(main(page).getByText('A short answer.')).toBeInViewport();
  await page.waitForTimeout(100);
  expect(await below(page)).toBeLessThan(2);
});
