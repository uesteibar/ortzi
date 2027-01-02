// Reading a chat: the day above each day, tables, the copy of code and the size of the text.
import type { Page } from '@playwright/test';
import type { Change, Conversation, Item, Push } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

/** Noon of a day, so many days back, so that no test depends on the hour at which it runs. */
const noon = (daysAgo: number) => {
  const day = new Date();
  day.setDate(day.getDate() - daysAgo);
  return day.setHours(12, 0, 0, 0);
};

const reply = (id: string, markdown: string, timeMs = noon(0)): Item => ({
  id,
  timeMs,
  body: { type: 'reply', markdown, streaming: false, to: null, parts: [] },
});

interface Wire {
  /** Opens a session of the fixture that holds these rows. */
  open(rows: Item[], more?: Partial<Conversation>): Promise<void>;
  /** A change to the open conversation, as the core sends it. */
  change(change: Change): void;
  /** Rows above the ones that the page holds. */
  older(rows: Item[]): void;
  /** How often the page asked for them. */
  asked: number;
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({ page, site, core, problems }, use) => {
    void problems;
    let shaped: Partial<Conversation> = {};
    let held: Conversation | undefined;
    let send: (push: Push) => void = () => {};
    const wire: Wire = {
      asked: 0,
      async open(rows, more = {}) {
        shaped = { ...more, items: rows };
        await botRow(page, 'Orbit').click();
        await page
          .getByRole('complementary', { name: 'Sessions' })
          .getByRole('button', { name: /MER-366/ })
          .click();
        await expect(main(page).getByRole('heading', { name: /MER-366/ })).toBeVisible();
      },
      change(change) {
        held = { ...held!, revision: held!.revision + 1 };
        send({
          event: 'patch',
          payload: { conversationId: held.id, revision: held.revision, change },
        });
      },
      older(rows) {
        wire.change({ type: 'itemsInserted', items: rows, beforeItemId: held!.items[0]!.id });
      },
    };
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      send = (push) => socket.send(JSON.stringify(push));
      socket.onMessage((message) => {
        // The test answers for the core.
        if (String(message).includes('"method":"loadOlder"')) return void wire.asked++;
        server.send(message);
      });
      server.onMessage((message) => {
        const sent = JSON.parse(String(message)) as Push;
        if (!('event' in sent) || sent.event !== 'conversation' || sent.payload.kind !== 'session') {
          return socket.send(message);
        }
        held = { ...sent.payload, firstNewItemId: null, ...shaped };
        send({ event: 'conversation', payload: held });
      });
    });
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await expect(botRow(page, 'Orbit')).toBeVisible();
    await use(wire);
  },
});

const main = (page: Page) => page.getByRole('main');
const days = (page: Page) => main(page).locator('.day');
/** What stands in the conversation, from the top: the days, "New" and the words of the rows. */
const outline = (page: Page) =>
  main(page)
    .locator('.day, .newline, .body p')
    .evaluateAll((nodes) =>
      nodes
        .map((node) => ({ text: node.textContent, top: node.getBoundingClientRect().top }))
        .sort((a, b) => a.top - b.top)
        .map((node) => node.text),
    );

test('the day stands above its first message, and above "New"', async ({ page, wire }) => {
  const long = new Date(2025, 11, 14, 12).getTime();
  const weekday = new Date(noon(3)).toLocaleDateString('en-GB', { weekday: 'long' });
  await wire.open(
    [
      reply('a', 'Long ago.', long),
      reply('b', 'Some days ago.', noon(3)),
      reply('c', 'The same day.', noon(3) + 60_000),
      reply('d', 'The day before.', noon(1)),
      reply('e', 'Now.'),
    ],
    { firstNewItemId: 'e' },
  );

  await expect(days(page)).toHaveCount(4);
  expect(await outline(page)).toEqual([
    '14 December 2025',
    'Long ago.',
    weekday,
    'Some days ago.',
    'The same day.',
    'Yesterday',
    'The day before.',
    'Today',
    'New',
    'Now.',
  ]);
});

test('the names of the days change when midnight passes', async ({ page, wire }) => {
  const late = new Date(2026, 11, 29, 23, 59, 30).getTime();
  await page.clock.install({ time: late });
  await wire.open([reply('a', 'Late.', late - 60_000)]);
  await expect(days(page)).toHaveText(['Today']);

  await page.clock.fastForward(60_000);

  await expect(days(page)).toHaveText(['Yesterday']);
});

test('the day moves up to older rows of the same day, and what he reads stays', async ({
  page,
  wire,
}) => {
  const rows = (from: number, to: number) =>
    Array.from({ length: to - from }, (_, i) =>
      reply(`r${from + i}`, `Message ${from + i}.`, noon(3) + (from + i) * 1000),
    );
  await wire.open(rows(40, 80), { hasOlder: true });
  const view = main(page).locator('.scroll');
  await expect(main(page).getByText('Message 79.')).toBeInViewport();
  await view.evaluate((n) => void (n.scrollTop = 0));
  await expect.poll(() => wire.asked).toBe(1);
  const first = main(page).getByText('Message 40.');
  await expect(days(page)).toBeInViewport();
  const stood = (await first.boundingBox())!.y;

  wire.older(rows(0, 40));

  await expect(main(page).getByText('Message 39.')).toBeInViewport();
  await page.waitForTimeout(100);
  expect(Math.abs((await first.boundingBox())!.y - stood)).toBeLessThanOrEqual(1);
  await view.evaluate((n) => void (n.scrollTop = 0));
  await expect(main(page).getByText('Message 0.', { exact: true })).toBeInViewport();
  expect((await outline(page)).slice(0, 2)).toEqual([expect.any(String), 'Message 0.']);
  await expect(days(page)).toHaveCount(1);
});

/** The words of the cells that stand on more than one line. */
const cutWords = (page: Page) =>
  main(page)
    .locator('th, td')
    .evaluateAll((cells) =>
      cells.flatMap((cell) => {
        const texts = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
        const cut: string[] = [];
        for (let text = texts.nextNode(); text; text = texts.nextNode()) {
          for (const word of text.textContent!.matchAll(/[\p{L}\p{N}]+/gu)) {
            const range = document.createRange();
            range.setStart(text, word.index);
            range.setEnd(text, word.index + word[0].length);
            if (range.getClientRects().length > 1) cut.push(word[0]);
          }
        }
        return cut;
      }),
    );

/** How far what is in a box reaches past its right edge. */
const past = (box: Element) => box.scrollWidth - box.clientWidth;

const table = (...rows: string[][]) =>
  [rows[0]!, rows[0]!.map(() => '---'), ...rows.slice(1)]
    .map((cells) => `| ${cells.join(' | ')} |`)
    .join('\n');

test('a table that does not fit scrolls sideways inside itself, with its words whole', async ({
  page,
  wire,
}) => {
  const columns = Array.from({ length: 9 }, (_, i) => i);
  const sentence = 'The worker still calls the retired endpoint twice a day until the new one ships.';
  await wire.open([
    reply(
      't',
      table(
        [...columns.map((i) => `Measurement${i}`), 'What I found'],
        [...columns.map(() => 'internationalisation'), sentence],
      ),
    ),
  ]);
  const box = main(page).locator('.body .tablex');

  await expect(box).toBeVisible();
  expect(await box.evaluate(past)).toBeGreaterThan(0);
  expect(await main(page).locator('.scroll').evaluate(past)).toBe(0);
  expect(await cutWords(page)).toEqual([]);
  // The column of text is as wide as text, not as wide as its longest word.
  const cell = main(page).getByRole('cell', { name: sentence });
  expect((await cell.boundingBox())!.width).toBeGreaterThan(180);
});

test('short cells stay on one line beside long text', async ({ page, wire }) => {
  const sentence = 'The worker still calls the retired endpoint twice a day until the new one ships. ';
  await wire.open([reply('s', table(['Builds', 'Notes'], ['on push', sentence.repeat(3)]))]);

  const cell = main(page).getByRole('cell', { name: 'on push' }).locator('div');
  const line = await cell.evaluate((node) => parseFloat(getComputedStyle(node).lineHeight));
  expect((await cell.boundingBox())!.height).toBeLessThan(line * 1.5);
});

test('a column stands to the side that its author gave it', async ({ page, wire }) => {
  await wire.open([reply('t', '| Item | Cost |\n| --- | ---: |\n| Disk | 40 |')]);

  await expect(main(page).getByRole('cell', { name: '40' })).toHaveCSS('text-align', /right$/);
  await expect(main(page).getByRole('columnheader', { name: 'Cost' })).toHaveCSS(
    'text-align',
    /right$/,
  );
  await expect(main(page).getByRole('columnheader', { name: 'Item' })).toHaveCSS(
    'text-align',
    'left',
  );
});

const CODE = 'Run this:\n\n```sh\ncd /srv\nmake publish\n```';
const copy = (page: Page) => main(page).getByRole('button', { name: 'Copy code' });
const copied = (page: Page) => main(page).getByRole('button', { name: 'Copied' });
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText());

test.describe('a code block', () => {
  test.use({ permissions: ['clipboard-read', 'clipboard-write'] });

  test('shows its copy on hover, copies the code alone and says that it did', async ({
    page,
    wire,
  }) => {
    await wire.open([reply('c', CODE)]);
    await expect(copy(page)).toHaveCSS('opacity', '0');

    await main(page).getByText('make publish').hover();
    await expect(copy(page)).toHaveCSS('opacity', '1');
    await copy(page).click();

    await expect(copied(page)).toBeVisible();
    expect(await clipboard(page)).toBe('cd /srv\nmake publish');
    await expect(copy(page)).toBeAttached();
    await expect(copied(page)).toHaveCount(0);
  });

  test('can be copied with the keyboard', async ({ page, wire }) => {
    await wire.open([reply('c', CODE)]);
    await page.keyboard.press('Shift');
    await copy(page).focus();
    await expect(copy(page)).toHaveCSS('opacity', '1');

    await page.keyboard.press('Enter');

    await expect(copied(page)).toBeVisible();
    expect(await clipboard(page)).toBe('cd /srv\nmake publish');
  });

  test('keeps its check while the reply grows', async ({ page, wire }) => {
    await wire.open([reply('c', CODE)]);
    await copy(page).click();
    await expect(copied(page)).toBeVisible();

    wire.change({ type: 'itemReplaced', item: reply('c', `${CODE}\n\nThen wait.`) });

    await expect(main(page).getByText('Then wait.')).toBeVisible();
    await expect(copied(page)).toBeVisible({ timeout: 100 });
  });

  test('shows no check when the copy is refused', async ({ page, wire }) => {
    await wire.open([reply('c', CODE)]);
    await page.evaluate(() => {
      navigator.clipboard.writeText = () => Promise.reject(new DOMException('NotAllowedError'));
    });

    await copy(page).click();
    await page.waitForTimeout(200);

    await expect(copied(page)).toHaveCount(0);
  });

  test('lets the end of a long line be read beside its copy', async ({ page, wire }) => {
    await wire.open([reply('c', `\`\`\`\n${'long '.repeat(60)}end\n\`\`\``)]);
    const block = main(page).locator('pre');
    await block.hover();
    await block.evaluate((n) => void (n.scrollLeft = n.scrollWidth));

    const end = await block.evaluate((n) => {
      // Code has its words marked: the text that holds the end.
      const walk = document.createTreeWalker(n, NodeFilter.SHOW_TEXT);
      let text = walk.nextNode()!;
      while (!text.textContent!.includes('end')) text = walk.nextNode()!;
      const range = document.createRange();
      range.setStart(text, text.textContent!.indexOf('end'));
      range.setEnd(text, text.textContent!.indexOf('end') + 3);
      return range.getBoundingClientRect().right;
    });
    expect(end).toBeLessThanOrEqual((await copy(page).boundingBox())!.x);
  });

  test('has its copy in a message from another bot too', async ({ page, wire }) => {
    await wire.open([
      { id: 'p', timeMs: noon(0), body: { type: 'peer', from: 'Juno', markdown: CODE, parts: [] } },
    ]);
    await main(page).getByRole('button', { name: 'Message from Juno' }).click();

    await copy(page).click();

    expect(await clipboard(page)).toBe('cd /srv\nmake publish');
  });
});

const reads = (page: Page) => main(page).locator('.body').last();
const field = (page: Page) => page.getByRole('textbox', { name: 'Message' });
/** Long enough to take more lines when its text grows. */
const long = (i: number) => reply(`m${i}`, `Message ${i}. ${'and more words '.repeat(12)}`, noon(1) + i);
/** How far the view is from the end of the conversation. */
const toEnd = (view: Element) => view.scrollHeight - view.scrollTop - view.clientHeight;

test.describe('the size of the text', () => {
  test('⌘+ and ⌘− step the chat and the field, ⌘0 brings it back, and it is kept', async ({
    page,
    wire,
  }) => {
    await wire.open([reply('a', 'Words.\n\n```\ncode\n```')]);
    const bot = botRow(page, 'Orbit');
    const listed = await bot.evaluate((n) => getComputedStyle(n).fontSize);
    await expect(reads(page)).toHaveCSS('font-size', '15px');

    await page.keyboard.press('Meta+Equal');
    await expect(reads(page)).toHaveCSS('font-size', '16px');
    await expect(field(page)).toHaveCSS('font-size', '16px');
    await page.keyboard.press('Meta+Shift+Equal');
    await expect(reads(page)).toHaveCSS('font-size', '17px');
    await page.keyboard.press('Meta+Minus');
    await expect(reads(page)).toHaveCSS('font-size', '16px');
    await page.keyboard.press('Meta+0');
    await expect(reads(page)).toHaveCSS('font-size', '15px');
    for (let i = 0; i < 9; i++) await page.keyboard.press('Meta+Equal');

    await expect(reads(page)).toHaveCSS('font-size', '24px');
    await expect(main(page).locator('pre')).toHaveCSS('font-size', /^(19\.9|20)/);
    await expect(bot).toHaveCSS('font-size', listed);
    await page.reload();
    await expect(reads(page)).toHaveCSS('font-size', '24px');
    for (let i = 0; i < 9; i++) await page.keyboard.press('Meta+Minus');
    await expect(reads(page)).toHaveCSS('font-size', '13px');
  });

  test('changes while he types, and the field takes the height of its text', async ({
    page,
    wire,
  }) => {
    await wire.open([reply('a', 'Words.')]);
    await field(page).fill('one\ntwo\nthree');
    const before = (await field(page).boundingBox())!.height;

    for (let i = 0; i < 4; i++) await page.keyboard.press('Meta+Equal');

    await expect(field(page)).toHaveValue('one\ntwo\nthree');
    await expect(field(page)).toBeFocused();
    expect((await field(page).boundingBox())!.height).toBeGreaterThan(before);
    expect(await field(page).evaluate((n) => n.scrollHeight - n.clientHeight)).toBeLessThanOrEqual(0);
  });

  test('keeps him at the end when he is at the end', async ({ page, wire }) => {
    await wire.open(Array.from({ length: 60 }, (_, i) => long(i)));
    const view = main(page).locator('.scroll');
    await expect(main(page).getByText('Message 59.')).toBeInViewport();

    for (const key of ['Equal', 'Equal', 'Equal', 'Equal', 'Minus', 'Equal', 'Equal', '0']) {
      await page.keyboard.press(`Meta+${key}`);
      await expect.poll(() => view.evaluate(toEnd)).toBeLessThan(1);
    }
  });

  test('keeps the same message in view when he reads above the end', async ({ page, wire }) => {
    await wire.open(Array.from({ length: 80 }, (_, i) => long(i)));
    const view = main(page).locator('.scroll');
    await expect(main(page).getByText('Message 79.')).toBeInViewport();
    await view.hover();
    await page.mouse.wheel(0, -2000);
    await page.waitForTimeout(400);
    // The first message whose top is in the view.
    const read = await view.evaluate((n) => {
      const top = n.getBoundingClientRect().top;
      const words = [...n.querySelectorAll('.body p')];
      const first = words
        .map((p) => ({ text: p.textContent!.split('.')[0]!, y: p.getBoundingClientRect().top - top }))
        .filter((p) => p.y >= 0)
        .sort((a, b) => a.y - b.y)[0]!;
      return first;
    });
    const stands = async () =>
      (await main(page).getByText(`${read.text}.`).boundingBox())!.y -
      (await view.boundingBox())!.y;

    for (const key of ['Equal', 'Equal', 'Equal', 'Equal', 'Equal', 'Minus', '0']) {
      await page.keyboard.press(`Meta+${key}`);
      await page.waitForTimeout(100);
      expect(Math.abs((await stands()) - read.y)).toBeLessThanOrEqual(1);
    }
  });

  test('is in the finder and in the sheet of shortcuts', async ({ page, wire }) => {
    await wire.open([reply('a', 'Words.')]);
    await page.keyboard.press('Meta+k');
    const finder = page.getByRole('dialog', { name: 'Search' });
    await finder.getByRole('combobox').fill('larger text');
    await finder.getByRole('option', { name: /Larger text/ }).click();
    await expect(reads(page)).toHaveCSS('font-size', '16px');

    await page.keyboard.press('Meta+Slash');
    const sheet = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
    for (const label of ['Larger text', 'Smaller text', 'Usual text size']) {
      await expect(sheet.getByText(label, { exact: true })).toBeVisible();
    }
  });
});
