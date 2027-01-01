// What was said: the finder's group "In messages", a result that opens at its message, and the find
// in the open chat. A mark is checked where he sees it: inside the view, and under nothing.
import type { Page } from '@playwright/test';
import type { Push } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

/** In the fixture, his words far above in the long chat, and a line of a tall reply above those. */
const FAR = { word: 'heron', his: 'Keep the heron camera on the old disk until spring.' };
const LONG = 'Home server migration log';
const SITE = 'Publish the site';
const GROUP = 'In messages';

interface Wire {
  /** Keeps back what was found in the messages, until `release`. */
  hold(): void;
  release(): void;
  /** How often older messages were looked through. */
  sought: number;
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({ page, site, core, problems }, use) => {
    void problems;
    let held: string[] | null = null;
    let send: (message: string) => void = () => {};
    const wire: Wire = {
      sought: 0,
      hold: () => void (held = []),
      release() {
        for (const message of held ?? []) send(message);
        held = null;
      },
    };
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      send = (message) => socket.send(message);
      socket.onMessage((message) => {
        if (String(message).includes('"method":"findOlder"')) wire.sought++;
        server.send(message);
      });
      server.onMessage((message) => {
        const text = String(message);
        const sent = JSON.parse(text) as Partial<Push>;
        if (held && sent.event === 'messagesFound') held.push(text);
        else send(text);
      });
    });
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await expect(botRow(page, 'Orbit')).toBeVisible();
    await use(wire);
  },
});

const main = (page: Page) => page.getByRole('main');
const title = (page: Page) => main(page).getByRole('heading', { level: 1 });
const view = (page: Page) => main(page).locator('.scroll');
const composer = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const finder = (page: Page) => page.getByRole('dialog', { name: 'Search' });
const group = (page: Page) => finder(page).locator('.f-lines');
const lit = (page: Page) => finder(page).locator('.f-row.sel');
const bar = (page: Page) => main(page).getByRole('search', { name: 'Find in this chat' });
const field = (page: Page) => bar(page).getByRole('textbox');
const count = (page: Page) => bar(page).getByRole('status');
const earlier = (page: Page) => bar(page).getByRole('button', { name: 'Earlier match' });
const later = (page: Page) => bar(page).getByRole('button', { name: 'Later match' });
const below = (page: Page) =>
  view(page).evaluate((n) => Math.round(n.scrollHeight - n.scrollTop - n.clientHeight));

async function search(page: Page, text: string) {
  await page.keyboard.press('Control+k');
  await expect(finder(page)).toBeVisible();
  await page.keyboard.type(text);
}

async function openSession(page: Page, bot: string, name: string) {
  await botRow(page, bot).click();
  const row = page.getByRole('complementary', { name: 'Sessions' });
  await row.getByRole('button', { name: new RegExp(name) }).click();
  await expect(title(page)).toHaveText(name);
}

/** The marks of the message that he is on: their words, and whether he sees the first of them. */
const onMatch = (page: Page) =>
  page.evaluate(() => {
    const ranges = [...(CSS.highlights.get('find-now') ?? [])] as Range[];
    const first = ranges[0];
    if (!first) return null;
    const at = first.getBoundingClientRect();
    const box = document.querySelector('main .scroll')!.getBoundingClientRect();
    const top = document.elementFromPoint(at.x + at.width / 2, at.y + at.height / 2);
    return {
      words: ranges.map((range) => range.toString().toLowerCase()),
      message: first.startContainer.parentElement!.closest('.slot')!.textContent!,
      seen:
        at.width > 0 &&
        at.top >= box.top &&
        at.bottom <= box.bottom &&
        at.left >= box.left &&
        at.right <= box.right &&
        !!top?.contains(first.startContainer),
    };
  });

/** He is on a message that says this, and its marks are where he sees them. */
async function expectOn(page: Page, says: string, words: string[]) {
  await expect
    .poll(async () => {
      const now = await onMatch(page);
      return now && { says: now.message.includes(says), words: now.words, seen: now.seen };
    })
    .toEqual({ says: true, words, seen: true });
}

const marks = (page: Page) =>
  page.evaluate(() => (CSS.highlights.get('find')?.size ?? 0) + (CSS.highlights.get('find-now')?.size ?? 0));

test('the finder lists the chats in which the words were said, below what it has at once', async ({
  page,
  wire,
}) => {
  wire.hold();
  await search(page, FAR.word);
  await expect(finder(page).locator('.empty')).toHaveCount(0);
  await page.waitForTimeout(600);
  // The local answer is empty, and the other one is not here.
  await expect(finder(page).locator('.empty')).toHaveCount(0);
  wire.release();

  await expect(finder(page).locator('.f-h')).toHaveText([GROUP]);
  await expect(group(page)).toHaveCount(2);
  const [archived, far] = [group(page).nth(0), group(page).nth(1)];
  await expect(archived).toContainText('Archived');
  await expect(archived).toHaveClass(/f-more/);
  await expect(far.locator('.f-t')).toHaveText(LONG);
  await expect(far.locator('.f-said')).toHaveText(`You: ${FAR.his}`);
  await expect(far.locator('.f-said b')).toHaveText(FAR.word);
  // The words are below the title and the place.
  const [above, words] = [await far.locator('.f-top').boundingBox(), await far.locator('.f-said').boundingBox()];
  expect(words!.y).toBeGreaterThanOrEqual(above!.y + above!.height);
});

test('nothing matches only when the messages have nothing either', async ({ page, wire }) => {
  wire.hold();
  await search(page, 'zebra crossing');
  await page.waitForTimeout(600);
  await expect(finder(page).locator('.empty')).toHaveCount(0);
  wire.release();
  await expect(finder(page).locator('.empty')).toHaveText('Nothing matches “zebra crossing”.');
});

test('the group that comes late leaves the highlight on its row, and ↵ takes that one', async ({
  page,
  wire,
}) => {
  wire.hold();
  await search(page, 'ortzi');
  const place = finder(page).getByRole('option', { name: 'New session in Orbit › Ortzi' });
  await expect(place).toBeVisible();
  while ((await place.getAttribute('aria-selected')) !== 'true') {
    await page.keyboard.press('ArrowDown');
  }
  wire.release();

  await expect(group(page)).toHaveCount(1);
  await expect(finder(page).locator('.f-h')).toHaveText(['Sessions', GROUP, 'New session']);
  await expect(lit(page)).toHaveCount(1);
  await expect(place).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowUp');
  await expect(group(page)).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(finder(page)).toBeHidden();
  await expect(title(page)).toHaveText('New session');
});

test('↵ before the group comes takes what he sees', async ({ page, wire }) => {
  wire.hold();
  await search(page, 'ortzi');
  const first = finder(page).getByRole('option').first();
  await expect(first.locator('.f-t')).toHaveText('Protocol audit');
  await expect(first).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Enter');
  wire.release();
  await expect(title(page)).toHaveText('Protocol audit');
  await expect(bar(page)).toHaveCount(0);
});

test('a result opens its chat at the message, far above, with the words marked', async ({
  page,
  wire,
}) => {
  await search(page, FAR.word);
  await group(page).filter({ hasText: LONG }).click();

  await expect(title(page)).toHaveText(LONG);
  await expect(field(page)).toHaveValue(FAR.word);
  await expect(field(page)).toBeFocused();
  await expectOn(page, FAR.his, [FAR.word]);
  await expect(count(page)).toHaveText('1 of 1');
  expect(wire.sought).toBe(1);
  // He is not at the end, and what is around the message is drawn.
  expect(await below(page)).toBeGreaterThan(1_000);
  await page.waitForTimeout(500);
  await expectOn(page, FAR.his, [FAR.word]);
});

test('↵ goes back through the older messages until there is none', async ({ page, wire }) => {
  await openSession(page, 'Sentinel', LONG);
  await page.keyboard.press('Control+f');
  await expect(field(page)).toBeFocused();
  await page.keyboard.type(FAR.word);
  // None of the loaded ones has it, and there are others.
  await expect(count(page)).toHaveText('↵ looks further back');
  expect(wire.sought).toBe(0);
  await page.keyboard.press('Enter');
  await expectOn(page, FAR.his, [FAR.word]);
  await expect(count(page)).toHaveText('1 of 1');

  // A line of a reply that is taller than the view: the line is in sight, not only the reply.
  await earlier(page).click();
  await expectOn(page, 'Camera 45 watches', [FAR.word]);
  await expect(count(page)).toHaveText('2 of 2');
  await later(page).click();
  await expectOn(page, FAR.his, [FAR.word]);

  // The beginning of the chat is reached: the last one stays, and it is the last.
  await field(page).press('Enter');
  await expectOn(page, 'Camera 45 watches', [FAR.word]);
  await field(page).press('Enter');
  await expect(count(page)).toHaveText('2 of 2');
  await expect(earlier(page)).toBeDisabled();
  await expectOn(page, 'Camera 45 watches', [FAR.word]);
});

test('⌘F marks every match, and steps from the newest to the oldest and back', async ({ page, wire }) => {
  void wire;
  await openSession(page, 'Orbit', SITE);
  await page.keyboard.press('Control+f');
  await expect(count(page)).toHaveText('');
  await page.keyboard.type('Publish');
  await expect(count(page)).toHaveText('1 of 4');
  // "Published", and the command.
  await expectOn(page, 'harbor publish --site', ['publish', 'publish']);
  await expect(later(page)).toBeDisabled();
  expect(await marks(page)).toBeGreaterThan(1);

  await page.keyboard.press('Enter');
  await expect(count(page)).toHaveText('2 of 4');
  await expectOn(page, 'Publish it, and give me the command', ['publish']);
  await earlier(page).click();
  await earlier(page).click();
  await expect(count(page)).toHaveText('4 of 4');
  await expectOn(page, 'Write down how to publish', ['publish']);
  await expect(earlier(page)).toBeDisabled();
  await field(page).press('Shift+Enter');
  await expect(count(page)).toHaveText('3 of 4');
  await later(page).click();
  await expect(count(page)).toHaveText('2 of 4');

  // Accents do not count, and every word does.
  await field(page).fill('commánd publish');
  await expect(count(page)).toHaveText('1 of 1');
  await field(page).fill('zebra');
  await expect(count(page)).toHaveText('No match');
  expect(await marks(page)).toBe(0);
});

test('a message of another bot opens for its match', async ({ page, wire }) => {
  void wire;
  await openSession(page, 'Orbit', SITE);
  await page.keyboard.press('Control+f');
  await page.keyboard.type('renews');
  await expect(count(page)).toHaveText('1 of 1');
  await expectOn(page, 'The domain renews in January.', ['renews']);
});

test('Esc closes the bar first: then it leaves the field, or stops the turn', async ({ page, wire }) => {
  void wire;
  await openSession(page, 'Orbit', SITE);
  await composer(page).click();
  await page.keyboard.press('Control+f');
  await page.keyboard.type('site');
  await expect(count(page)).toHaveText(/^1 of /);
  await composer(page).click();
  await page.keyboard.press('Escape');
  await expect(bar(page)).toHaveCount(0);
  expect(await marks(page)).toBe(0);
  await expect(composer(page)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(composer(page)).not.toBeFocused();

  // From the field of the bar the focus goes back to where it was.
  await composer(page).click();
  await page.keyboard.press('Control+f');
  await expect(field(page)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(composer(page)).toBeFocused();

  // MER-378: a turn runs.
  await openSession(page, 'Orbit', 'MER-378 · Saved views: server');
  const stop = main(page).getByRole('button', { name: 'Stop', exact: true });
  await expect(stop).toBeVisible();
  await page.keyboard.press('Control+f');
  await page.keyboard.type('plan');
  await page.keyboard.press('Escape');
  await expect(bar(page)).toHaveCount(0);
  await expect(stop).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(stop).toBeHidden();
});

test('the bar closes with its chat, and a new session has none', async ({ page, wire }) => {
  void wire;
  await openSession(page, 'Orbit', SITE);
  await page.keyboard.press('Control+f');
  await page.keyboard.type('site');
  await expect(bar(page)).toBeVisible();
  await botRow(page, 'Juno').click();
  await expect(title(page)).toHaveText('Juno');
  await expect(bar(page)).toHaveCount(0);
  await page.keyboard.press('Alt+n');
  await expect(title(page)).toHaveText('New session');

  // Nor does the key open the browser's own, here or under the finder.
  await page.evaluate(() => {
    const seen = window as unknown as { kept_: boolean[] };
    seen.kept_ = [];
    window.addEventListener('keydown', (e) => {
      if (e.key === 'f') setTimeout(() => seen.kept_.push(e.defaultPrevented));
    }, true);
  });
  await page.keyboard.press('Control+f');
  await page.keyboard.press('Control+k');
  await expect(finder(page)).toBeVisible();
  await page.keyboard.press('Control+f');
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { kept_: boolean[] }).kept_))
    .toEqual([true, true]);
  await expect(bar(page)).toHaveCount(0);
});

test('while a reply streams, a match far above stays in sight, and the end is followed again after', async ({
  page,
  wire,
}) => {
  void wire;
  await openSession(page, 'Sentinel', LONG);
  await composer(page).fill('Tell me the state of the move.');
  await page.keyboard.press('Enter');
  const status = main(page).locator('.status');
  await expect(status).toBeVisible();
  await page.keyboard.press('Control+f');
  await page.keyboard.type(FAR.word);
  await page.keyboard.press('Enter');
  await expectOn(page, FAR.his, [FAR.word]);
  const top = () => view(page).locator('.slot', { hasText: FAR.his }).boundingBox();
  const before = (await top())!.y;
  await expect(status).toBeHidden({ timeout: 20_000 });
  expect(Math.abs((await top())!.y - before)).toBeLessThan(2);
  await expectOn(page, FAR.his, [FAR.word]);

  await page.keyboard.press('Escape');
  await main(page).getByRole('button', { name: /^Go to bottom/ }).click();
  await expect.poll(() => below(page)).toBeLessThan(2);
  await composer(page).fill('And now?');
  await page.keyboard.press('Enter');
  await expect(status).toBeVisible();
  await expect(status).toBeHidden({ timeout: 20_000 });
  expect(await below(page)).toBeLessThan(2);
});

for (const side of ['left', 'right'] as const) {
  test(`at 900×600 with the sidebar at the ${side} the bar moves nothing and covers no match`, async ({
    page,
    wire,
  }) => {
    void wire;
    await page.setViewportSize({ width: 900, height: 600 });
    if (side === 'right') {
      await search(page, 'Move the sidebar to the right');
      await expect(lit(page)).toContainText('to the right');
      await page.keyboard.press('Enter');
    }
    await openSession(page, 'Orbit', SITE);
    const oldest = view(page).locator('.slot', { hasText: 'Where does the Harbor site build?' });
    await view(page).evaluate((n) => (n.scrollTop = 0));
    await expect(oldest).toBeInViewport();
    await page.waitForTimeout(300);
    const rows = () => view(page).locator('.slot').evaluateAll((all) => all.map((n) => n.getBoundingClientRect().y));
    const before = await rows();
    await page.keyboard.press('Control+f');
    await expect(bar(page)).toBeVisible();
    expect(await rows()).toEqual(before);
    const [pill, chat] = [(await bar(page).boundingBox())!, (await main(page).boundingBox())!];
    expect(pill.x).toBeGreaterThan(chat.x);
    expect(pill.x + pill.width).toBeLessThan(chat.x + chat.width);

    // The oldest message is his, at the top right: where the bar is.
    await page.keyboard.type('build');
    await expect(count(page)).toHaveText(/ of /);
    while (await earlier(page).isEnabled()) await page.keyboard.press('Enter');
    await expectOn(page, 'Where does the Harbor site build?', ['build']);
  });
}

test('what a step says is no match, also while the steps are open', async ({ page, wire }) => {
  void wire;
  await openSession(page, 'Orbit', 'Bug bash');
  const line = view(page).locator('.steps-h');
  await line.click();
  await expect(view(page).locator('.step', { hasText: 'cargo test' }).first()).toBeVisible();
  await page.keyboard.press('Control+f');
  await page.keyboard.type('cargo');
  await expect(count(page)).toHaveText('No match');
  expect(await marks(page)).toBe(0);
});

test('a match that he goes to just after he opened the steps stays in sight', async ({ page, wire }) => {
  void wire;
  await openSession(page, 'Orbit', SITE);
  await composer(page).fill('work 60');
  await composer(page).press('Enter');
  const line = view(page).locator('.steps-h');
  await expect(line).toBeVisible({ timeout: 25_000 });
  await page.keyboard.press('Control+f');
  await page.keyboard.type('Write down how to publish');
  await expect(count(page)).toHaveText('1 of 1');
  await composer(page).focus();
  await view(page).evaluate((node) => (node.scrollTop = node.scrollHeight));
  await line.click();
  await field(page).press('Enter');
  await field(page).fill('Write down how');
  await expectOn(page, 'Write down how to publish', ['write', 'down', 'how']);
  await page.waitForTimeout(1_200);
  await expectOn(page, 'Write down how to publish', ['write', 'down', 'how']);
});
