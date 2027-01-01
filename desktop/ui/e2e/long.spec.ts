// A long conversation draws fast. The fixture's are short, so the test stands between the core and
// the page and hands it a long one. The times are taken in the page, and printed.
import type { Page } from '@playwright/test';
import type { Change, Conversation, Item, Push } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

const ROWS = 600;
/** The rows that a conversation has when it opens, if the others follow. */
const FIRST = 40;
const PATCHES = 50;
// The aims are 200 ms and no task over 100 ms. The limits are loose, for a machine that is busy.
const PAINT_MS = 600;
const TASK_MS = 400;
const KEY_MS = 300;
/** The longest that a burst takes to show (docs/design.md, "Chat"). */
const REVEAL_MS = 2000;

const prose = (i: number) =>
  `The **${i}th** answer, with \`inline code\`, a [link](https://example.org/${i}) and words. ` +
  'It wraps over several lines of the column, as a reply of a bot does. '.repeat(3);

const longReply = (i: number) =>
  [
    `## Part ${i}`,
    prose(i),
    '- one point of the list\n- another, with [its link](https://example.org/a)\n- a third',
    '```rust\nfn main() {\n    for n in 0..10 {\n        println!("{n}");\n    }\n}\n```',
    '| stop | time | seats |\n|---|---|---|\n| Alde | 08:10 | 4 |\n| Mendi | 08:40 | 0 |',
    prose(i + 1),
  ].join('\n\n');

function item(i: number): Item {
  const at = { id: `long-${i}`, timeMs: 0 };
  if (i % 8 === 2) {
    const text = `Look at ${i}, please.`;
    return { ...at, body: { type: 'user', text, steer: false, voiceSeconds: null, files: [], notSent: null } };
  }
  if (i % 8 === 6) return { ...at, body: { type: 'receipt', text: `Ran ${i} commands` } };
  const markdown = i === ROWS - 1 ? 'The newest message.' : longReply(i);
  return { ...at, body: { type: 'reply', markdown, streaming: false, to: null, parts: [] } };
}

interface Wire {
  /** From now on a conversation that opens is a long one. */
  long: boolean;
  /** The snapshot has its newest rows, and the others follow as one change above them. */
  late: boolean;
  push(change: Change): void;
}

interface Timed {
  /** Set just before the long conversation is asked for. */
  armed_?: boolean;
  /** When its snapshot reached the page. */
  from_?: number;
  /** When its last item did: later than the snapshot when the items follow it. */
  all_?: number;
  tasks_: [start: number, length: number][];
  /** The rows of the long conversation that were put in the page, by index. */
  drawn_: number[];
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({ page, site, core, problems }, use) => {
    void problems;
    let id = '';
    let revision = 0;
    let send: (message: Push) => void = () => {};
    const wire: Wire = {
      long: false,
      late: false,
      push(change) {
        revision += 1;
        send({ event: 'patch', payload: { conversationId: id, revision, change } });
      },
    };
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      send = (message) => socket.send(JSON.stringify(message));
      server.onMessage((message) => {
        const sent = JSON.parse(String(message)) as Push;
        // The test's patches take the revisions: those of the core would be out of step.
        if ('event' in sent && sent.event === 'patch' && sent.payload.conversationId === id) return;
        if (!('event' in sent) || sent.event !== 'conversation' || !wire.long)
          return socket.send(message);
        const held: Conversation = sent.payload;
        id = held.id;
        revision = held.revision;
        const items = Array.from({ length: ROWS }, (_, i) => item(i));
        const newest = items.slice(-FIRST);
        send({ event: 'conversation', payload: { ...held, items: wire.late ? newest : items } });
        if (wire.late)
          wire.push({
            type: 'itemsInserted',
            items: items.slice(0, -FIRST),
            beforeItemId: newest[0]!.id,
          });
      });
    });
    await page.addInitScript(() => {
      const timed = window as unknown as Timed;
      timed.tasks_ = [];
      timed.drawn_ = [];
      new MutationObserver((changes) => {
        if (timed.from_ === undefined) return;
        for (const node of changes.flatMap((change) => [...change.addedNodes]))
          if (node instanceof HTMLElement && node.classList.contains('slot'))
            timed.drawn_.push(Number(node.dataset.index));
      }).observe(document, { childList: true, subtree: true });
      new PerformanceObserver((list) => {
        for (const task of list.getEntries()) timed.tasks_.push([task.startTime, task.duration]);
      }).observe({ type: 'longtask', buffered: true });
      // The oldest row: with it, all of them are here.
      const oldest = '"long-0"';
      const parse = JSON.parse;
      JSON.parse = (text, reviver) => {
        if (timed.armed_ && timed.from_ === undefined && text.startsWith('{"event":"conversation"'))
          timed.from_ = performance.now();
        if (timed.armed_ && timed.all_ === undefined && text.includes(oldest))
          timed.all_ = performance.now();
        return parse(text, reviver);
      };
    });
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await expect(botRow(page, 'Orbit')).toBeVisible();
    await use(wire);
  },
});

const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });

/**
 * The moment of the first paint that has `text` at the end of the conversation, in view. It gives
 * the time since `from`, or since the snapshot, and the longest task of that time, 0 under 50 ms.
 */
const painted = (page: Page, text: string, from?: number) =>
  page.evaluate(
    async ({ text, from }) => {
      const timed = window as unknown as Timed;
      const there = () => {
        const view = document.querySelector('main .scroll');
        const last = view && [...view.querySelectorAll('.slot')].at(-1);
        if (!view || !last?.textContent!.includes(text)) return false;
        const end = last.getBoundingClientRect().bottom;
        return end <= view.getBoundingClientRect().bottom + 1;
      };
      const frame = () => new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
      while (!there()) await frame();
      const start = from ?? timed.from_!;
      const took = performance.now() - start;
      // The observer reports after the task.
      await new Promise((done) => setTimeout(done, 100));
      const tasks = timed.tasks_.filter(([at, length]) => at + length > start && at < start + took);
      return { took: Math.round(took), longest: Math.round(Math.max(0, ...tasks.map((t) => t[1]))) };
    },
    { text, from },
  );

const now = (page: Page) => page.evaluate(() => performance.now());

const stream = (wire: Wire, i: number) =>
  wire.push({
    type: 'textAppended',
    itemId: 'streamed',
    text: i % 10 === 9 ? `\n\n\`\`\`\nstep ${i}\n\`\`\`\n\n` : ` and part ${i} of the reply`,
  });

const begin = (wire: Wire) =>
  wire.push({
    type: 'itemAdded',
    item: {
      id: 'streamed',
      timeMs: 0,
      body: { type: 'reply', markdown: 'It starts.', streaming: true, to: null, parts: [] },
    },
  });

for (const late of [false, true]) {
  test(`${ROWS} items ${late ? 'whose older ones follow' : 'at once'} open, stream and take keys`, async ({
    page,
    wire,
  }) => {
    // An idle session of the fixture: nothing but the test changes it.
    await botRow(page, 'Orbit').click();
    const session = page
      .getByRole('complementary', { name: 'Sessions' })
      .getByRole('button', { name: /MER-366/ });
    // Its chat is there before the long one is asked for.
    await expect(main(page).getByRole('heading', { name: /Orbit/ })).toBeVisible();
    wire.long = true;
    wire.late = late;
    await page.evaluate(() => void ((window as unknown as Timed).armed_ = true));
    await session.click();
    const opened = await painted(page, 'The newest message.');
    const arrived = await page.evaluate(() => {
      const { all_, from_ } = window as unknown as Timed;
      return Math.round(all_! - from_!);
    });

    // Only rows near the end were drawn: none from the top, which was never in view. An index
    // below `FIRST` is also one of the newest rows, before the older ones came above them.
    const drawn = await page.evaluate(() => (window as unknown as Timed).drawn_);
    expect(drawn.filter((i) => i < ROWS / 2 && !(late && i < FIRST))).toEqual([]);

    begin(wire);
    await expect(main(page).getByText('It starts.')).toBeVisible();
    const start = await now(page);
    for (let i = 0; i < PATCHES; i++) stream(wire, i);
    const streamed = await painted(page, `part ${PATCHES - 2} of the reply`, start);

    // He types while the reply goes on: from each key to the frame that shows it.
    await field(page).click();
    await page.evaluate(() => {
      const waits: number[] = [];
      (window as unknown as { waits_: number[] }).waits_ = waits;
      addEventListener(
        'keydown',
        () => {
          const from = performance.now();
          requestAnimationFrame(() => setTimeout(() => waits.push(performance.now() - from)));
        },
        true,
      );
    });
    let more = PATCHES;
    const going = setInterval(() => stream(wire, more++), 20);
    await page.keyboard.type('typing while the reply streams', { delay: 15 });
    clearInterval(going);
    const waits = await page.evaluate(() => (window as unknown as { waits_: number[] }).waits_);
    const slowest = Math.round(Math.max(...waits));

    console.log(
      `${ROWS} items ${late ? 'whose older ones follow' : 'at once'}: opened in ${opened.took} ms ` +
        `(longest task ${opened.longest}, the oldest item had arrived after ${arrived} ms), ${PATCHES} patches in ${streamed.took} ms ` +
        `(longest task ${streamed.longest}), slowest key ${slowest} ms`,
    );
    expect(opened.took).toBeLessThan(PAINT_MS);
    // The patches come in one burst, which shows at a pace.
    expect(streamed.took).toBeLessThan(REVEAL_MS + PAINT_MS);
    expect(Math.max(opened.longest, streamed.longest)).toBeLessThan(TASK_MS);
    expect(slowest).toBeLessThan(KEY_MS);
  });
}
