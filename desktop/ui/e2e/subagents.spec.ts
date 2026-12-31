// The subagents of a conversation: a row for each where the bot started them, until the last is
// over and they close into one line.
import type { Locator, Page } from '@playwright/test';
import type { Item, Push, Subagent, SubagentState } from '../src/core/types';
import { botRow, expect, test } from './harness';

/** The fixture's three end within twelve seconds after their conversation opens. */
const ENDS = { timeout: 20_000 };

const main = (app: Page) => app.getByRole('main');
const group = (app: Page) => main(app).locator('.ags');
const row = (app: Page, goal: string) => group(app).locator('.ag-r', { hasText: goal });
const session = (app: Page, name: string) =>
  app.getByRole('complementary', { name: 'Sessions' }).locator('.srow', { hasText: name });
const box = async (at: Locator) => (await at.boundingBox())!;

async function openSession(app: Page, bot: string, name: string) {
  await botRow(app, bot).click();
  await session(app, name).click();
  await expect(main(app).getByRole('heading', { level: 1 })).toHaveText(name);
}

test('each subagent has a row until the last is over, and then they are one line', async ({ app }) => {
  await openSession(app, 'Sentinel', 'Backup schedule');
  await expect(group(app).locator('.ags-h')).toHaveText('3 subagents running');
  // Above what the bot said after it started them.
  const after = main(app).getByText('They run in the background.');
  expect((await box(group(app))).y).toBeLessThan((await box(after)).y);

  const restore = row(app, 'Check that the last backups can be restored');
  const logs = row(app, 'Read how long each run');
  const space = row(app, 'Work out the free space');
  await expect(group(app).locator('.ag-r')).toHaveCount(3);
  await expect(restore.locator('.ag-t')).toHaveText(/^1m \d\ds$/);
  // The time counts.
  const first = await restore.locator('.ag-t').textContent();
  await expect(restore.locator('.ag-t')).not.toHaveText(first!);

  // The turn is over, so he writes as in a quiet chat, and the lists say that it works.
  await expect(main(app).getByRole('textbox', { name: 'Message' })).toHaveAttribute(
    'placeholder',
    'Message Sentinel',
  );
  await expect(main(app).getByRole('button', { name: 'Stop', exact: true })).toHaveCount(0);
  await expect(main(app).locator('.status')).toHaveCount(0);
  await expect(session(app, 'Backup schedule')).toHaveAttribute('data-mark', 'work');

  await expect(group(app).locator('.ags-h')).toHaveText('2 of 3 subagents running', ENDS);
  await expect(restore).toHaveAccessibleName(
    /^Check that the last backups can be restored, finished, 1m \d\ds$/,
  );
  await expect(space).toHaveAccessibleName('Work out the free space, running');
  await expect(group(app).locator('.ags-h')).toHaveText('1 of 3 subagents running', ENDS);
  await expect(logs.locator('.ag-t')).toHaveText(/^Failed · 1m \d\ds$/);
  await expect(session(app, 'Backup schedule')).toHaveAttribute('data-mark', 'work');

  const line = main(app).getByRole('button', { name: /^2 of 3 subagents finished, 1 failed · 1m \d\ds$/ });
  await expect(line).toHaveAttribute('aria-expanded', 'false', ENDS);
  await expect(main(app).getByText('You can move the job to 02:00.')).toBeVisible();
  await expect(session(app, 'Backup schedule')).not.toHaveAttribute('data-mark', 'work');
  await expect.poll(async () => (await box(group(app))).height).toBe(26);

  await line.click();
  await expect(line).toHaveAttribute('aria-expanded', 'true');
  await expect.poll(async () => (await box(group(app))).height).toBe(26 + 3 * 34);
  await line.click();
  await expect.poll(async () => (await box(group(app))).height).toBe(26);
});

test('an open row shows the task, then what it found, and holds the group open', async ({ app }) => {
  await openSession(app, 'Sentinel', 'Backup schedule');
  const space = row(app, 'Work out the free space');
  await space.click();
  await expect(space).toHaveAttribute('aria-expanded', 'true');
  const body = group(app).locator('.ag-b');
  await expect(body).toHaveText('Work out the free space\nHow many more nights does the disk hold?');

  await expect(body.locator('strong')).toHaveText('34 more nights', ENDS);
  await expect(body.getByRole('button', { name: 'Copy code' })).toHaveCount(1);
  const line = group(app).getByRole('button', { name: /^2 of 3 subagents finished, 1 failed/ });
  await expect(line).toHaveAttribute('aria-expanded', 'true');

  // Closing the row leaves the others where they are: he closes the group himself.
  await space.click();
  await expect(body).toHaveCount(0);
  await expect(line).toHaveAttribute('aria-expanded', 'true');
  await line.click();
  await expect(line).toHaveAttribute('aria-expanded', 'false');
});

test('a group in a history is closed, and opens with the keys', async ({ app }) => {
  await openSession(app, 'Orbit', 'MER-357 · Due reminders');
  const line = main(app).getByRole('button', { name: '1 of 3 subagents finished, 1 stopped, 1 ended · 2m 05s' });
  await expect(line).toHaveAttribute('aria-expanded', 'false');

  await line.focus();
  await app.keyboard.press('Enter');
  await expect(line).toHaveAttribute('aria-expanded', 'true');
  await app.keyboard.press('Tab');
  await expect(row(app, 'Check the reminders across time zones')).toBeFocused();
  await app.keyboard.press('Space');
  await expect(group(app).getByText('A reminder goes out at 09:00')).toBeVisible();

  await expect(row(app, 'Read how the old clients').locator('.ag-t')).toHaveText('Stopped · 52s');
  // One that says nothing of what it found has its task to show.
  const ended = row(app, 'Count the issues that have a due date');
  await expect(ended.locator('.ag-t')).toHaveText('Ended');
  await ended.click();
  await expect(group(app).locator('.ag-d')).toHaveText('Count the issues that have a due date');

  // Closed, its rows are out of the way of the keys.
  await line.click();
  await line.focus();
  await app.keyboard.press('Tab');
  await expect(main(app).getByRole('textbox', { name: 'Message' })).toBeFocused();
});

test('one subagent alone is a row with no line over it', async ({ app }) => {
  await openSession(app, 'Juno', 'Spare keys');
  await expect(group(app).locator('.ags-h')).toHaveCount(0);
  const one = main(app).getByRole('button', { name: 'Find a locksmith who copies security keys, finished, 1m 14s' });
  await expect(one).toHaveAttribute('aria-expanded', 'false');
  await one.click();
  await expect(group(app).locator('.ag-b li')).toHaveCount(2);
  await one.click();
  await expect(group(app).locator('.ag-b')).toHaveCount(0);
});

const reply = (id: string, markdown: string): Item => ({
  id,
  timeMs: 0,
  body: { type: 'reply', markdown, streaming: false, to: null },
});
const replies = (name: string, count: number) =>
  Array.from({ length: count }, (_, i) => reply(`${name}${i}`, `Short ${name} ${i}.`));
const GOALS = ['Look at the tides', 'Count the boats', 'Read the harbour log'];
/** Three subagents in these states. Only one that is over has found something. */
function subagents(states: SubagentState[], found = 'It is done.'): Item {
  const rows = states.map(
    (state, i): Subagent => ({
      id: `one:${i}`,
      goal: GOALS[i]!,
      task: `${GOALS[i]}\n${'Look twice.\n'.repeat(8)}`,
      state,
      startedMs: Date.now() - 60_000,
      endedMs: state === 'running' ? null : Date.now(),
      found: state === 'running' ? null : found,
    }),
  );
  const over = !states.includes('running');
  const line = over ? 'All of them are over' : 'Some of them run';
  const body = { type: 'subagents' as const, line, tookMs: over ? 60_000 : null, subagents: rows };
  return { id: 'group', timeMs: 0, body };
}

/** The app with these items in its first conversation, which changes only as the test says. */
async function staged(page: Page, site: string, core: string, items: Item[]) {
  let send = (_push: Push) => {};
  let at = { conversationId: '', revision: 0 };
  await page.routeWebSocket(core, (socket) => {
    send = (push) => socket.send(JSON.stringify(push));
    socket.connectToServer().onMessage((message) => {
      const push = JSON.parse(String(message)) as Push;
      if ('event' in push && push.event === 'patch') return;
      if (!('event' in push) || push.event !== 'conversation') return socket.send(message);
      const { id, revision } = push.payload;
      at = { conversationId: id, revision };
      send({ ...push, payload: { ...push.payload, items, firstNewItemId: null, hasOlder: false } });
    });
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await expect(group(page).or(main(page).getByText('Short'))).not.toHaveCount(0);
  return (item: Item) => {
    at = { ...at, revision: at.revision + 1 };
    send({ event: 'patch', payload: { ...at, change: { type: 'itemReplaced', item } } });
  };
}

const scroller = (page: Page) => main(page).locator('.scroll');
const toEnd = (page: Page) =>
  scroller(page).evaluate((node) => node.scrollHeight - node.scrollTop - node.clientHeight);

test('the view stays at the end while rows change and the group closes', async ({ page, site, core, problems }) => {
  void problems;
  const change = await staged(page, site, core, [
    ...replies('before', 30),
    subagents(['running', 'running', 'running']),
    reply('last', 'They are off.'),
  ]);
  const last = main(page).getByText('They are off.');
  await expect(last).toBeInViewport();
  expect(await toEnd(page)).toBeLessThan(1);
  const { y } = await box(last);

  change(subagents(['finished', 'failed', 'running']));
  await expect(group(page).locator('[data-state="failed"]')).not.toHaveCount(0);
  expect((await box(last)).y).toBeCloseTo(y, 0);

  change(subagents(['finished', 'failed', 'finished']));
  await expect.poll(async () => (await box(group(page))).height).toBe(26);
  expect(await toEnd(page)).toBeLessThan(1);
  expect((await box(last)).y).toBeCloseTo(y, 0);
});

test('further up, the message he reads stays where it is while a group above it closes', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const change = await staged(page, site, core, [
    ...replies('before', 5),
    subagents(['running', 'running', 'running']),
    ...replies('after', 40),
  ]);
  const read = main(page).getByText('Short after 3.');
  // The line of the group is above the view and comes back into it, then all of the group is above.
  for (const top of [50, 300]) {
    change(subagents(['running', 'running', 'running']));
    await scroller(page).evaluate((node) => (node.scrollTop = 0));
    await expect.poll(async () => (await box(group(page))).height).toBe(26 + 3 * 34);
    await expect(read).toBeInViewport();
    const offset = (await box(group(page))).y - (await box(scroller(page))).y;
    await page.mouse.move(700, 400);
    await page.mouse.wheel(0, offset + top);
    await expect.poll(async () => (await box(group(page))).y).toBeLessThan((await box(scroller(page))).y);
    const { y } = await box(read);
    change(subagents(['finished', 'failed', 'finished']));
    await page.waitForTimeout(500);
    expect((await box(read)).y).toBeCloseTo(y, 0);
  }
});

/** Presses `at` with the mouse itself, as `click` may scroll the view first. It must not move. */
async function pressInPlace(page: Page, at: Locator) {
  const { x, y, height } = await box(at);
  await page.mouse.click(x + 40, y + height / 2);
  await page.waitForTimeout(500);
  expect((await box(at)).y).toBeCloseTo(y, 0);
}

test('at the end, what he opens stays under the pointer', async ({ page, site, core, problems }) => {
  void problems;
  await staged(page, site, core, [
    ...replies('before', 30),
    subagents(['finished', 'finished', 'finished']),
    reply('last', 'They are off.'),
  ]);
  const line = group(page).getByRole('button', { name: /^All of them are over/ });
  await expect(line).toBeInViewport();
  await pressInPlace(page, line);
  await expect(line).toHaveAttribute('aria-expanded', 'true');
  await pressInPlace(page, row(page, GOALS[0]!));
  await expect(group(page).locator('.ag-b')).toHaveText('It is done.');
});

test('with the line of its group above the view, a row stays under the pointer, and open out of sight', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const change = await staged(page, site, core, [
    ...replies('before', 5),
    subagents(['finished', 'running', 'running']),
    ...replies('after', 40),
  ]);
  await expect(main(page).getByText('Short after 39.')).toBeInViewport();
  await scroller(page).evaluate((node) => (node.scrollTop = 0));
  const [tides, boats] = [row(page, GOALS[0]!), row(page, GOALS[1]!)];
  await expect(tides).toBeInViewport();
  const top = (await box(scroller(page))).y;
  const by = (await box(tides)).y - top - 10;
  await scroller(page).evaluate((node, down) => (node.scrollTop += down), by);
  await expect.poll(async () => (await box(group(page))).y).toBeLessThan(top);

  await pressInPlace(page, boats);
  await expect(group(page).locator('.ag-b')).toContainText('Look twice.');
  await pressInPlace(page, boats);
  await expect(group(page).locator('.ag-b')).toHaveCount(0);
  await pressInPlace(page, tides);
  await expect(group(page).locator('.ag-b')).toHaveText('It is done.');

  await main(page).getByRole('button', { name: /^Go to bottom/ }).click();
  await expect(group(page)).toHaveCount(0);
  await scroller(page).evaluate((node) => (node.scrollTop = 0));
  await expect(group(page).locator('.ag-b')).toHaveText('It is done.');

  // What an open row holds changes in place.
  change(subagents(['finished', 'running', 'running'], 'It is done twice.'));
  await expect(group(page).locator('.ag-b')).toHaveText('It is done twice.');
});

test('the end of each is said once, and the keys stay when the group closes', async ({ page, site, core, problems }) => {
  void problems;
  const change = await staged(page, site, core, [
    subagents(['finished', 'running', 'running']),
    reply('last', 'They are off.'),
  ]);
  const said = main(page).locator('[aria-live="polite"]', { hasText: 'Subagent' });
  await expect(row(page, GOALS[0]!)).toBeVisible();
  // What was over before he came is no news.
  await expect(said).toHaveCount(0);
  await row(page, GOALS[2]!).focus();

  change(subagents(['finished', 'failed', 'running']));
  await expect(said).toHaveText('Subagent failed: Count the boats');
  // The time of the one that runs is not part of what is said.
  await page.waitForTimeout(1_200);
  await expect(said).toHaveText('Subagent failed: Count the boats');

  change(subagents(['finished', 'failed', 'finished']));
  await expect(said).toHaveText('Subagent finished: Read the harbour log');
  await expect(group(page).locator('.ags-h')).toBeFocused();
});
