import type { SearchResults } from '../../../core/bindings/ts/SearchResults';
import { expect, test } from './harness';

/** The groups with nothing typed, while something waits for him. */
const HEADS = ['Waiting for you', 'Recent', 'Bot chats', 'Commands', 'More'];

/** A second client of the core of the test: what it asks of it, the page sees too. */
async function client(core: string) {
  const socket = new WebSocket(core);
  await new Promise((done, fail) => {
    socket.onopen = done;
    socket.onerror = () => fail(new Error('The core did not take another client'));
  });
  let last = 0;
  const call = <T = null>(method: string, params: object) =>
    new Promise<T>((done, fail) => {
      const id = ++last;
      const hear = ({ data }: MessageEvent) => {
        const answer = JSON.parse(String(data));
        if (answer.id !== id) return;
        socket.removeEventListener('message', hear);
        if (answer.error) fail(new Error(`${method}: ${JSON.stringify(answer.error)}`));
        else done(answer.result);
      };
      socket.addEventListener('message', hear);
      socket.send(JSON.stringify({ id, method, params }));
    });
  return { call, leave: () => socket.close() };
}

test('Ctrl+K opens the finder, typing filters, ↓ and ↵ open the second row, Esc closes', async ({
  app,
}) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const field = finder.getByRole('combobox', { name: 'Search bot chats and sessions' });
  const rows = finder.getByRole('option');
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Orbit');

  await app.keyboard.press('Control+k');
  await expect(field).toBeFocused();
  await expect(finder.locator('.f-h')).toHaveText(HEADS);
  await expect(rows.first()).toHaveAttribute('aria-selected', 'true');
  const all = await rows.count();

  await app.keyboard.type('MER-37');
  await expect(finder.locator('.f-h')).toHaveText(['Sessions']);
  expect(await rows.count()).toBeLessThan(all);
  const second = await rows.nth(1).locator('.f-t').innerText();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');

  await expect(finder).toBeHidden();
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText(second);
  await expect(app.getByRole('textbox', { name: 'Message' })).toBeFocused();

  await app.getByRole('button', { name: 'Search', exact: true }).click();
  await expect(field).toHaveValue('');
  await app.keyboard.press('Escape');
  await expect(finder).toBeHidden();
});

test('with nothing typed, what waits is first, then the five latest of the rest', async ({
  app,
}) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const rows = finder.getByRole('option');
  await app.keyboard.press('Control+k');

  await expect(finder.locator('.f-h')).toHaveText(HEADS);
  // What needs him, the longest waiting first, then what is unread. Then "Recent": sessions
  // and bot chats, the latest first. Orbit is unread too, but its chat is on screen.
  const waiting = ['Juno', 'MER-377 · Workspace switch opens the last page', 'UI stack research'];
  const recent = [
    'MER-378 · Saved views: server',
    'Protocol audit',
    'Sentinel',
    'Gift ideas',
    'Orbit',
  ];
  for (const [at, title] of [...waiting, ...recent].entries()) {
    await expect(rows.nth(at).locator('.f-t')).toHaveText(title);
  }
  await expect(finder.locator('.f-h:text("Recent") + [role=option] .f-t')).toHaveText(recent[0]!);
  // A chat up there is under no other group.
  for (const name of [...waiting, 'Sentinel']) {
    await expect(rows.filter({ has: app.getByText(name, { exact: true }) })).toHaveCount(1);
  }

  // The first row that waits is the selected one.
  await expect(rows.first()).toHaveAttribute('aria-selected', 'true');
  await app.keyboard.press('Enter');
  await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Juno');
});

test('a chat that he has read and left is not waiting any more', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const rows = finder.getByRole('option');
  // The other unread chat: leaving it reads it.
  await app.keyboard.press('Control+k');
  await rows.filter({ hasText: 'UI stack research' }).click();
  await app.keyboard.press('Control+k');
  await rows.filter({ hasText: 'MER-378' }).click();

  await app.keyboard.press('Control+k');
  // Only what needs him is left: "Recent" starts on the third row.
  await expect(finder.locator('.f-h:text("Recent") + [role=option] .f-t')).toHaveText(
    'MER-378 · Saved views: server',
  );
  await expect(rows.nth(2).locator('.f-t')).toHaveText('MER-378 · Saved views: server');
});

test('of an old and a new session that match, the new one is first', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  await app.keyboard.press('Control+k');
  // The word stands earlier in the old title, which would put it first on the match alone.
  await app.keyboard.type('page');

  const titles = finder.getByRole('option').locator('.f-t');
  await expect(titles.filter({ hasText: 'Search reaches every page' }).first()).toBeVisible();
  const shown = await titles.allInnerTexts();
  const newer = shown.findIndex((t) => t.startsWith('MER-377'));
  const older = shown.findIndex((t) => t.endsWith('Search reaches every page'));
  expect(newer).toBeGreaterThanOrEqual(0);
  expect(newer).toBeLessThan(older);
});

test('a query that matches a place offers a new session there', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  await app.keyboard.press('Control+k');
  await app.keyboard.type('meridian');
  await expect(finder.getByRole('option', { name: 'New session in Orbit › Meridian' })).toBeVisible();

  await app.keyboard.press('Control+a');
  await app.keyboard.type('qqq');
  await expect(finder.getByText('Nothing matches “qqq”.')).toBeVisible();
});

test('opening a session opens its collapsed project', async ({ app }) => {
  await app.getByRole('navigation', { name: 'Bots' }).getByRole('button', { name: /^Orbit\./ }).click();
  const sessions = app.getByRole('complementary', { name: 'Sessions' });
  const header = sessions.getByRole('region', { name: 'Meridian' }).locator('.gh');
  await header.click();
  await expect(header).toHaveAttribute('aria-expanded', 'false');

  await app.keyboard.press('Control+k');
  await app.keyboard.type('MER-377');
  await app.keyboard.press('Enter');

  await expect(header).toHaveAttribute('aria-expanded', 'true');
  await expect(sessions.getByRole('button', { name: /MER-377/ })).toBeVisible();
});

test('commands come first, ranked by the core, with their keys', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const rows = finder.getByRole('option');
  const row = app.locator('.srow[data-session]', { hasText: 'MER-366' });
  await row.focus();
  await app.keyboard.press('Control+k');
  // With nothing typed, only the sheet is offered, the last command before "More".
  await expect(finder.locator('.f-h')).toHaveText(HEADS);
  await expect(finder.locator('.f-h:text("Commands") + [role=option]')).toContainText(
    'Keyboard shortcuts',
  );

  // A chain of word starts.
  await app.keyboard.type('kesh');
  await expect(finder.locator('.f-h').first()).toHaveText('Commands');
  await expect(rows.first()).toContainText('Keyboard shortcuts');
  await expect(rows.first().locator('kbd')).toHaveText(['?', 'Ctrl', '/']);
  await app.keyboard.press('Enter');

  // It runs for where he was before the finder.
  const sheet = app.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet.getByRole('heading', { level: 3 }).first()).toHaveText(
    'Lists: bots and sessions · where you are',
  );
  await app.keyboard.press('Escape');
  await expect(row).toBeFocused();
});

test('a command of the open chat is offered and runs, ⌃N and ⌃P move', async ({ app }) => {
  const finder = app.getByRole('dialog', { name: 'Search' });
  const rows = finder.getByRole('option');
  await app.keyboard.press('Control+k');
  await app.keyboard.type('deny');
  await expect(finder.getByRole('option', { name: /^Deny/ })).toHaveCount(0);

  await app.keyboard.press('Escape');
  await app.keyboard.press('Control+j');
  await app.keyboard.press('Control+j');
  const card = app.getByRole('group', { name: 'Approval waiting for you' });
  await expect(card).toBeVisible();
  await app.keyboard.press('Control+k');
  await expect(rows.first()).toBeVisible();
  await app.keyboard.press('Control+n');
  await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
  await app.keyboard.press('Control+p');
  await expect(rows.first()).toHaveAttribute('aria-selected', 'true');

  await app.keyboard.type('deny');
  await expect(rows.first()).toContainText('Deny');
  await app.keyboard.press('Enter');
  await expect(card).toBeHidden();
  await expect(app.getByRole('main').locator('.row.receipt').last()).toContainText('Denied');
});

test('when nothing needs him, Ctrl+K ↵ twice goes on to the next chat that waits', async ({
  app,
  core,
}) => {
  const first = app
    .getByRole('dialog', { name: 'Search' })
    .locator('.f-h:text("Waiting for you") + [role=option] .f-t');
  const heading = app.getByRole('main').getByRole('heading', { level: 1 });

  // Both requests are answered elsewhere. Their turns end off screen, so those chats are unread.
  const other = await client(core);
  await other.call('answerApproval', {
    conversationId: 's_mer377',
    requestId: 'r_mer377',
    decision: 'deny',
  });
  await other.call('answerQuestion', {
    conversationId: 'c_juno',
    requestId: 'r_juno',
    answer: 'Fri 8 Jan, 12:00',
  });
  let waiting: SearchResults['waiting'] = [];
  await expect
    .poll(async () => {
      ({ waiting } = await other.call<SearchResults>('search', { query: '' }));
      return waiting.map((row) => `${row.conversationId} ${row.mark}`).sort();
    })
    .toEqual(['c_juno unread', 's_mer377 unread', 's_ortzi_stack unread']);
  other.leave();

  for (const { title } of waiting.slice(0, 2)) {
    await app.keyboard.press('Control+k');
    await expect(first).toHaveText(title);
    await app.keyboard.press('Enter');
    await expect(heading).toHaveText(title);
  }
});
