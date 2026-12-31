// PageUp and PageDown scroll the chat by about a page and ⌘↑ goes to the top of what is loaded,
// also from the composer. Where something else is open, or another field has the focus, the keys
// keep what they do there.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

/** The fixture's long conversation: 40 rows at first, then 100 older ones per call. */
const FIRST = 40;
const OLDER = 100;

const main = (app: Page) => app.getByRole('main');
const view = (app: Page) => main(app).locator('.scroll');
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const height = (app: Page) => view(app).evaluate((n) => n.clientHeight);
const top = (app: Page) => view(app).evaluate((n) => Math.round(n.scrollTop));
const below = (app: Page) =>
  view(app).evaluate((n) => Math.round(n.scrollHeight - n.scrollTop - n.clientHeight));
const lastIndex = (app: Page) =>
  main(app)
    .locator('.slot')
    .evaluateAll((slots) => Math.max(...slots.map((s) => Number((s as HTMLElement).dataset.item ?? 0))));
const caret = (app: Page) =>
  field(app).evaluate((n: HTMLTextAreaElement) => [n.selectionStart, n.selectionEnd]);

async function openLong(app: Page) {
  await botRow(app, 'Sentinel').click();
  await sessions(app)
    .getByRole('button', { name: /Home server migration log/ })
    .click();
  await expect(main(app).getByRole('heading', { name: /Home server migration log/ })).toBeVisible();
  await expect.poll(() => below(app)).toBeLessThan(2);
}

/** A draft with the caret inside it. */
async function draft(app: Page) {
  await field(app).fill('a draft to keep');
  await field(app).evaluate((n: HTMLTextAreaElement) => n.setSelectionRange(2, 5));
}

async function expectDraftKept(app: Page) {
  await expect(field(app)).toBeFocused();
  await expect(field(app)).toHaveValue('a draft to keep');
  expect(await caret(app)).toEqual([2, 5]);
}

/**
 * Marks the first row that starts below the top of the view, or below `part` of its height. Older
 * rows that come do not change which row it is.
 */
const mark = (app: Page, part: number) =>
  view(app).evaluate((n, part) => {
    const from = n.getBoundingClientRect().top + n.clientHeight * part;
    n.querySelector('.slot[data-marked]')?.removeAttribute('data-marked');
    const rows = [...n.querySelectorAll<HTMLElement>('.slot')]
      .map((row) => ({ row, at: row.getBoundingClientRect().top - from }))
      .filter((row) => row.at >= 0)
      .sort((a, b) => a.at - b.at);
    rows[0]!.row.dataset.marked = 'yes';
  }, part);

/** How far below the top of the view the marked row stands. */
const stands = (app: Page) =>
  view(app).evaluate(
    (n) =>
      n.querySelector('.slot[data-marked]')!.getBoundingClientRect().top -
      n.getBoundingClientRect().top,
  );

/** Presses `key`, and says by how much the row that stood at `part` of the view moved down. */
async function moved(app: Page, key: string, part: number) {
  await mark(app, part);
  const before = await stands(app);
  await app.keyboard.press(key);
  // The new place is painted and the rows around it are measured.
  await app.waitForTimeout(100);
  return (await stands(app)) - before;
}

/** About a page: most of the view, so that a line or two of it stays in sight. */
async function expectAPage(app: Page, by: number) {
  const page = await height(app);
  expect(by).toBeGreaterThan(page * 0.75);
  expect(by).toBeLessThan(page);
}

test('PageUp and PageDown scroll the chat by about a page, and the draft stays', async ({ app }) => {
  await openLong(app);
  await draft(app);
  await expectAPage(app, await moved(app, 'PageUp', 0));
  await expectDraftKept(app);
  await expectAPage(app, await moved(app, 'PageUp', 0));
  await expectAPage(app, -(await moved(app, 'PageDown', 0.9)));
  await expectDraftKept(app);
});

test('they scroll the chat with nothing focused', async ({ app }) => {
  await openLong(app);
  await field(app).blur();
  await expectAPage(app, await moved(app, 'PageUp', 0));
  await expectAPage(app, -(await moved(app, 'PageDown', 0.9)));
});

test('a held PageUp goes on, a page at a time', async ({ app }) => {
  await openLong(app);
  await draft(app);
  for (let press = 0; press < 3; press++) await app.keyboard.down('PageUp');
  await app.keyboard.up('PageUp');
  await expect.poll(() => below(app)).toBeGreaterThan((await height(app)) * 2);
});

for (const key of ['Meta+ArrowUp', 'Control+ArrowUp']) {
  test(`${key} goes to the top of what is loaded, and older messages come`, async ({ app }) => {
    await openLong(app);
    await draft(app);
    expect(await lastIndex(app)).toBe(FIRST - 1);
    await app.keyboard.press(key);
    await expect.poll(() => lastIndex(app)).toBeGreaterThanOrEqual(OLDER);
    // The row that was the first one is where he reads, with the older ones above it.
    await expect(main(app).locator(`.slot[data-item="${OLDER}"]`)).toBeInViewport();
    await expect.poll(() => top(app)).toBeGreaterThan(await height(app));
    await expectDraftKept(app);
  });
}

test('after PageUp the view stays where it is while a reply streams', async ({ app }) => {
  await openLong(app);
  await field(app).fill('and the next one?');
  await app.keyboard.press('Enter');
  await expect(main(app).getByText(/^Got it\./)).toBeVisible();
  await app.keyboard.press('PageUp');
  await app.waitForTimeout(100);
  await mark(app, 0);
  const at = await stands(app);
  // The turn goes on, and ends.
  await expect(main(app).getByRole('button', { name: 'Stop' })).toHaveCount(0);
  await app.waitForTimeout(200);
  expect(Math.abs((await stands(app)) - at)).toBeLessThanOrEqual(1);
  expect(await below(app)).toBeGreaterThan(200);
});

/** Whether the app kept the last key for itself. */
async function watchKept(app: Page) {
  await app.evaluate(() => {
    addEventListener(
      'keydown',
      (e) => void ((window as unknown as { kept_: boolean }).kept_ = e.defaultPrevented),
      true,
    );
  });
  return () => app.evaluate(() => (window as unknown as { kept_: boolean }).kept_);
}

const ELSEWHERE: [string, (app: Page) => Promise<unknown>][] = [
  ['the finder', (app) => app.keyboard.press('Meta+k')],
  ['the help sheet', (app) => app.keyboard.press('Meta+/')],
  ['the settings', (app) => app.keyboard.press('Meta+,')],
  ['the drop-down of the composer', (app) => app.keyboard.press('Shift+Meta+m')],
  ['a menu', (app) => main(app).locator('.chead .ct').click({ button: 'right' })],
  [
    'the list of "/"',
    async (app) => {
      await field(app).fill('/');
      await expect(app.getByRole('listbox', { name: 'Skills' })).toBeVisible();
    },
  ],
  ['another text field', (app) => sessions(app).getByRole('textbox').focus()],
];

for (const [what, open] of ELSEWHERE) {
  test(`with ${what}, the keys keep what they do there`, async ({ app }) => {
    await openLong(app);
    // Not at the end, so that either way has somewhere to go.
    await app.keyboard.press('PageUp');
    await app.waitForTimeout(100);
    const kept = await watchKept(app);
    await open(app);
    await app.waitForTimeout(100);
    const at = await top(app);
    for (const key of ['PageUp', 'PageDown', 'Meta+ArrowUp']) {
      await app.keyboard.press(key);
      expect(await kept(), key).toBe(false);
    }
    await app.waitForTimeout(100);
    expect(await top(app)).toBe(at);
  });
}

test('the help sheet lists them with the newest message', async ({ app }) => {
  await openLong(app);
  await app.keyboard.press('Meta+/');
  const group = app
    .getByRole('dialog', { name: 'Keyboard shortcuts' })
    .locator('section', { hasText: 'In a chat' });
  for (const [label, cap] of [
    ['Page up', 'Page Up'],
    ['Page down', 'Page Down'],
    ['Oldest loaded message', '↑'],
    ['Newest message', '↓'],
  ]) {
    await expect(group.locator('.help-r', { hasText: label }).locator('kbd').last()).toHaveText(cap!);
  }
});
