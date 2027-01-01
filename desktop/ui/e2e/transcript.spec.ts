// Where the conversation is scrolled to, and that no row is drawn over another. The fixture's
// conversations are short, so the test stands between the core and the page: it puts tall rows
// above them and pushes patches of its own.
import type { Page } from '@playwright/test';
import type { Change, Conversation, Item, Push } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

const OLD_ROWS = 40;
const TALL = Array.from({ length: 12 }, (_, i) => `Paragraph ${i} of a long reply.`).join('\n\n');

const reply = (id: string, markdown: string, streaming = false): Item => ({
  id,
  timeMs: 0,
  body: { type: 'reply', markdown, streaming, to: null, parts: [] },
});

/** Rows of very different heights, so that no guess of a height is right. */
const older = (): Item[] =>
  Array.from({ length: OLD_ROWS }, (_, i) =>
    reply(`old-${i}`, i % 3 === 0 ? TALL : `Short reply ${i}.`),
  );

interface Wire {
  /** The snapshot comes without items, and they follow as patches, as from a gateway. */
  late: boolean;
  push(change: Change): void;
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({ page, site, core, problems }, use) => {
    void problems;
    let id = '';
    let revision = 0;
    // The patches of the test take revisions, so those of the core move up by as many.
    let ahead = 0;
    let send: (message: Push) => void = () => {};
    const wire: Wire = {
      late: false,
      push(change) {
        ahead += 1;
        revision += 1;
        send({ event: 'patch', payload: { conversationId: id, revision, change } });
      },
    };
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      send = (message) => socket.send(JSON.stringify(message));
      server.onMessage((message) => {
        const sent = JSON.parse(String(message)) as Push;
        if (!('event' in sent)) return socket.send(message);
        if (sent.event === 'patch' && sent.payload.conversationId === id) {
          revision = sent.payload.revision + ahead;
          return send({ event: 'patch', payload: { ...sent.payload, revision } });
        }
        if (sent.event !== 'conversation') return socket.send(message);
        const held: Conversation = sent.payload;
        const items = [...older(), ...held.items];
        id = held.id;
        ahead = 0;
        revision = held.revision;
        send({ event: 'conversation', payload: { ...held, items: wire.late ? [] : items } });
        if (wire.late) for (const item of items) wire.push({ type: 'itemAdded', item });
      });
    });
    // A window that is hidden is told of no size. A test says when this one is.
    await page.addInitScript(() => {
      const Observer = window.ResizeObserver;
      window.ResizeObserver = class extends Observer {
        constructor(report: ResizeObserverCallback) {
          super((entries, observer) => {
            if (!(window as { hidden_?: boolean }).hidden_) report(entries, observer);
          });
        }
      };
    });
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await expect(botRow(page, 'Orbit')).toBeVisible();
    await use(wire);
  },
});

const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const view = (page: Page) => main(page).locator('.scroll');
const goDown = (page: Page) => main(page).getByRole('button', { name: /^Go to bottom/ });
const lastBubble = (page: Page) => main(page).locator('.row.me').last();

/** How far the view is from the bottom, in pixels. */
const below = (page: Page) =>
  view(page).evaluate((n) => Math.round(n.scrollHeight - n.scrollTop - n.clientHeight));
const scrollTop = (page: Page) => view(page).evaluate((n) => n.scrollTop);
const scrollUp = async (page: Page, by: number) => {
  await view(page).hover();
  await page.mouse.wheel(0, -by);
  await expect.poll(() => below(page)).toBeGreaterThan(by - 50);
};

/** Pairs of rows that are drawn over each other. */
const overlaps = (page: Page) =>
  main(page)
    .locator('.slot')
    .evaluateAll((slots) => {
      const boxes = slots
        .map((s) => ({ box: s.getBoundingClientRect(), text: s.textContent!.slice(0, 30) }))
        .sort((a, b) => a.box.top - b.box.top);
      return boxes
        .slice(1)
        .flatMap((next, i) =>
          next.box.top < boxes[i]!.box.bottom - 1 ? [`${boxes[i]!.text} / ${next.text}`] : [],
        );
    });

/** An idle session: nothing but the test changes it. */
async function open(page: Page) {
  await botRow(page, 'Orbit').click();
  await page
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-366/ })
    .click();
  // Its heading, not the composer: the conversation before has one too.
  await expect(main(page).getByRole('heading', { name: /MER-366/ })).toBeVisible();
}

/** What every painted frame of the conversation showed: the distance to the bottom. */
const watchFrames = (page: Page) =>
  page.evaluate(() => {
    const frames: number[] = [];
    (window as unknown as { frames_: number[] }).frames_ = frames;
    const look = () => {
      const n = document.querySelector('main .scroll');
      if (n?.querySelector('.slot')) {
        frames.push(Math.round(n.scrollHeight - n.scrollTop - n.clientHeight));
      }
      requestAnimationFrame(() => setTimeout(look));
    };
    look();
  });
const framesSeen = (page: Page) =>
  page.evaluate(() => (window as unknown as { frames_: number[] }).frames_);

for (const late of [false, true]) {
  test(`a conversation opens at its newest message, ${late ? 'rows that follow' : 'rows at once'}`, async ({
    page,
    wire,
  }) => {
    wire.late = late;
    await watchFrames(page);
    await open(page);
    await expect.poll(async () => (await framesSeen(page)).length).toBeGreaterThan(20);
    expect(await below(page)).toBeLessThan(2);
    expect((await framesSeen(page)).filter((distance) => distance > 1)).toEqual([]);
  });
}

test('what he sends is wholly in view, and a reply that grows keeps it so', async ({
  page,
  wire,
}) => {
  await open(page);
  await expect.poll(() => below(page)).toBeLessThan(2);

  const lines = Array.from({ length: 8 }, (_, i) => `line ${i} of what he says`);
  await field(page).fill(lines.join('\n'));
  await field(page).press('Enter');
  await expect(lastBubble(page)).toContainText('line 7 of what he says');
  await expect(lastBubble(page)).toBeInViewport({ ratio: 1 });
  await expect.poll(() => below(page)).toBeLessThan(2);

  wire.push({ type: 'itemAdded', item: reply('new', 'It starts.', true) });
  for (let i = 0; i < 5; i++) wire.push({ type: 'textAppended', itemId: 'new', text: `\n\n${TALL}` });
  const grown = main(page).locator('.row.bot').filter({ hasText: 'It starts.' });
  await expect(grown).toContainText('Paragraph 11');
  await expect.poll(() => below(page)).toBeLessThan(2);
});

test('after he scrolled up, nothing pulls him down', async ({ page, wire }) => {
  await open(page);
  await expect.poll(() => below(page)).toBeLessThan(2);
  await scrollUp(page, 600);
  const at = await scrollTop(page);

  wire.push({ type: 'itemAdded', item: reply('new', 'It starts.', true) });
  wire.push({ type: 'textAppended', itemId: 'new', text: `\n\n${TALL}` });
  await expect.poll(() => below(page)).toBeGreaterThan(800);
  expect(await scrollTop(page)).toBe(at);
});

test('what he reads inside a reply stays while the rest of it comes in', async ({ page, wire }) => {
  await open(page);
  await expect.poll(() => below(page)).toBeLessThan(2);
  wire.push({ type: 'itemAdded', item: reply('new', 'It starts.', true) });
  for (let i = 0; i < 5; i++) wire.push({ type: 'textAppended', itemId: 'new', text: `\n\n${TALL}` });
  const grows = main(page).locator('.row.bot').last();
  await expect(grows.locator('p')).toHaveCount(61);
  await expect.poll(() => below(page)).toBeLessThan(2);

  await scrollUp(page, 300);
  const top = () => grows.locator('p').nth(50).evaluate((n) => n.getBoundingClientRect().top);
  const at = await top();
  wire.push({ type: 'textAppended', itemId: 'new', text: `\n\n${TALL}` });
  await expect(grows.locator('p')).toHaveCount(73);
  expect(Math.abs((await top()) - at)).toBeLessThanOrEqual(1);
});

test('far above the bottom, a button leads back and says that something is new', async ({
  page,
  wire,
}) => {
  await open(page);
  await expect.poll(() => below(page)).toBeLessThan(2);
  await expect(goDown(page)).toBeHidden();
  await scrollUp(page, 300);
  await expect(goDown(page)).toBeHidden();
  await scrollUp(page, 1500);
  await expect(goDown(page)).toHaveAccessibleName('Go to bottom');

  wire.push({ type: 'itemAdded', item: reply('new', 'News from below.') });
  await expect(goDown(page)).toHaveAccessibleName('Go to bottom, new messages below');
  await goDown(page).click();
  await expect.poll(() => below(page)).toBeLessThan(2);
  await expect(goDown(page)).toBeHidden();
  await expect(main(page).getByText('News from below.')).toBeInViewport();

  await scrollUp(page, 1500);
  await expect(goDown(page)).toHaveAccessibleName('Go to bottom');
});

/** A long message: it grows the composer past its limit, wraps, and then loses its last lines. */
const KEYS = [
  ...Array.from('a\nb\nc\nd\ne\nf\ng\nh\ni\n', (c) => (c === '\n' ? 'Shift+Enter' : c)),
  ...'and then a long line that has to wrap '.repeat(2),
  ...Array<string>(88).fill('Backspace'),
];

/**
 * Where the conversation and the composer stand after a key. Two frames: the first paints it, and
 * the second brings the news of a scroll made during the first.
 */
const stand = (page: Page) =>
  page.evaluate(async () => {
    const frame = () => new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
    await frame();
    await frame();
    const view = document.querySelector('main .scroll')!;
    const composer = document.querySelector('main .composer')!.getBoundingClientRect();
    const ends = [...view.querySelectorAll('.slot')].map(
      (row) => row.getBoundingClientRect().bottom,
    );
    return {
      top: view.scrollTop,
      moves: (window as unknown as { moves_: number }).moves_,
      height: composer.height,
      gap: composer.top - Math.max(...ends),
    };
  });

for (const up of [0, 600]) {
  test(`typing moves nothing it need not, ${up ? 'scrolled up' : 'at the end'}`, async ({
    page,
    wire,
  }) => {
    void wire;
    await open(page);
    await expect.poll(() => below(page)).toBeLessThan(2);
    if (up) await scrollUp(page, up);
    await field(page).click();
    await view(page).evaluate((n) => {
      const counted = window as unknown as { moves_: number };
      counted.moves_ = 0;
      n.addEventListener('scroll', () => counted.moves_++);
    });

    let was = await stand(page);
    const heights = new Set([was.height]);
    let full = false;
    for (const [i, key] of KEYS.entries()) {
      await page.keyboard.press(key);
      const now = await stand(page);
      const at = `key ${i}, ${key}`;
      heights.add(now.height);
      full ||= await field(page).evaluate((n) => n.scrollHeight > n.clientHeight);
      // Scrolled up, what he reads stays where it is. At the end, the last row stays above the
      // composer, and only a new height of the composer moves it.
      if (up) expect([now.top, now.moves], at).toEqual([was.top, was.moves]);
      else {
        expect(now.gap, at).toBeGreaterThanOrEqual(0);
        expect(await below(page), at).toBeLessThan(2);
        if (now.height === was.height)
          expect([now.top, now.moves], at).toEqual([was.top, was.moves]);
      }
      was = now;
    }
    // It did grow line by line, to where the text scrolls inside it, and shrink again.
    expect(full).toBe(true);
    expect(heights.size).toBeGreaterThan(3);
    expect(was.height).toBeLessThan(Math.max(...heights));
  });
}

test('the rows below a reply that comes in at a pace move down with it', async ({ page, wire }) => {
  await open(page);
  await expect.poll(() => below(page)).toBeLessThan(2);
  // No new size is reported: the list has to measure what it draws itself.
  await page.evaluate(() => void ((window as { hidden_?: boolean }).hidden_ = true));
  wire.push({ type: 'itemAdded', item: reply('grows', 'Short.', true) });
  wire.push({ type: 'textAppended', itemId: 'grows', text: `\n\n${TALL}` });
  wire.push({ type: 'itemAdded', item: reply('last', 'The end.') });

  const grows = main(page).locator('.slot', { hasText: 'Short.' });
  await expect(grows).toContainText('Paragraph 0 of a long reply.');
  // Every frame until the reply is all in.
  const over = await grows.evaluate(
    (slot) =>
      new Promise<number>((done) => {
        let most = 0;
        const look = () => {
          const next = slot.parentElement!.lastElementChild!;
          most = Math.max(
            most,
            slot.getBoundingClientRect().bottom - next.getBoundingClientRect().top,
          );
          const coming = slot.querySelector('span[style]');
          if (coming || !slot.textContent!.includes('Paragraph 11')) requestAnimationFrame(look);
          else done(most);
        };
        requestAnimationFrame(look);
      }),
  );
  expect(over).toBeLessThan(1);
});

test('rows that changed while the view was hidden are not drawn over each other', async ({
  page,
  wire,
}) => {
  await open(page);
  await expect.poll(() => below(page)).toBeLessThan(2);
  wire.push({ type: 'itemAdded', item: reply('grows', 'Short.', true) });
  await expect(main(page).getByText('Short.', { exact: true })).toBeVisible();

  const hidden = (value: boolean) =>
    page.evaluate((v) => void ((window as { hidden_?: boolean }).hidden_ = v), value);
  await hidden(true);
  wire.push({ type: 'textAppended', itemId: 'grows', text: `\n\n${TALL}` });
  wire.push({ type: 'itemReplaced', item: reply('old-39', TALL) });
  wire.push({ type: 'itemAdded', item: reply('tall', TALL) });
  wire.push({ type: 'textAppended', itemId: 'tall', text: `\n\n${TALL}` });
  wire.push({ type: 'itemAdded', item: reply('last', 'The end.') });
  await page.waitForTimeout(200);
  await hidden(false);

  await expect(main(page).getByText('The end.')).toBeInViewport();
  await expect.poll(() => below(page)).toBeLessThan(2);
  await expect.poll(() => overlaps(page)).toEqual([]);
  // Up to the top, row by row.
  for (let i = 0; i < 12; i++) {
    await view(page).evaluate((n) => void (n.scrollTop -= n.clientHeight));
    await page.waitForTimeout(50);
    expect(await overlaps(page)).toEqual([]);
  }
});
