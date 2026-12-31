// The keyboard of docs/design.md: letters act on what has the focus, ⌘ keys work everywhere.
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const CONTROLS = 'Model, effort and approvals';

const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const main = (app: Page) => app.getByRole('main');
const heading = (app: Page) => main(app).getByRole('heading', { level: 1 });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const session = (app: Page, title: string) =>
  sessions(app).locator('.srow[data-session]', { hasText: title });
const header = (app: Page, project: string) =>
  sessions(app).locator('.gh', { hasText: project });
const sheet = (app: Page) => app.getByRole('dialog', { name: 'Keyboard shortcuts' });
/** The letters that the focused row shows in place of its time. */
const caps = (row: Locator) => row.locator('.rkeys kbd:visible');

const CONTRACT = 'MER-366';
const STACK = 'UI stack research';
const WORKING = 'MER-378';

/** Opens a session and leaves its composer, so that nothing has the focus. */
async function openSession(app: Page, title: string) {
  await session(app, title).click();
  await expect(heading(app)).toContainText(title);
  await rest(app);
}

async function rest(app: Page) {
  await app.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
}

test.describe('lists', () => {
  test('J and K move the focus ring, and the focused row shows its keys', async ({ app }) => {
    await expect(session(app, CONTRACT)).toBeVisible();
    await session(app, CONTRACT).focus();
    await app.keyboard.press('j');
    await app.keyboard.press('k');
    const row = session(app, CONTRACT);
    await expect(row).toBeFocused();
    await expect(caps(row)).toHaveText(['↵', 'E', 'R']);
    await expect(row.locator('.sat')).toBeHidden();
    await expect(row).toHaveCSS('outline-width', '2px');
    await expect(row).toHaveCSS('outline-color', 'rgb(15, 15, 15)');

    await app.keyboard.press('j');
    await expect(row).not.toBeFocused();
    await expect(caps(row)).toHaveCount(0);
    await expect(row.locator('.sat')).toBeVisible();
  });

  test('the caps of a session row take no more room than the longest time', async ({ app }) => {
    const row = session(app, CONTRACT);
    const title = () => row.locator('.st').evaluate((n) => n.getBoundingClientRect().width);
    // Set here: which row of the fixture says it depends on the hour of the day.
    await row.locator('.sat').evaluate((n) => (n.textContent = 'Yesterday'));
    const withTime = await title();
    await row.focus();
    await app.keyboard.press('j');
    await app.keyboard.press('k');
    await expect(caps(row)).toHaveCount(3);
    // Within a pixel: the two widths round differently.
    expect(await title()).toBeGreaterThan(withTime - 1);
  });

  test('a row shows only the keys that act on it', async ({ app }) => {
    await session(app, CONTRACT).focus();
    await app.keyboard.press('k');
    // A working session can not be archived.
    await expect(session(app, WORKING)).toBeFocused();
    await expect(caps(session(app, WORKING))).toHaveText(['↵', 'R']);

    // The rail has no room for caps: the list of bots has them.
    await app.keyboard.press('Control+b');
    await botRow(app, 'Sentinel').focus();
    await app.keyboard.press('k');
    await expect(botRow(app, 'Orbit')).toBeFocused();
    await expect(caps(botRow(app, 'Orbit'))).toHaveText(['↵', 'P']);
    await botRow(app, 'Orbit').press('ArrowRight');
    await expect(caps(sessions(app).locator('.bcrow'))).toHaveText(['↵', 'U']);
    await app.keyboard.press('j');
    await expect(caps(header(app, 'Meridian'))).toHaveText(['↵', 'C']);
  });

  test('with nothing focused, J enters the sessions at the open one', async ({ app }) => {
    await openSession(app, CONTRACT);
    await app.keyboard.press('j');
    await expect(session(app, CONTRACT)).toBeFocused();
  });

  test('C starts a draft in the project of the row', async ({ app }) => {
    await session(app, STACK).focus();
    await app.keyboard.press('c');
    await expect(heading(app)).toHaveText('New session');
    await expect(main(app)).toContainText('Ortzi');
    await expect(field(app)).toBeFocused();
    await expect(field(app)).toHaveValue('');
  });

  test('R renames the focused session, and Ctrl+Z restores what E archived', async ({ app }) => {
    await session(app, STACK).focus();
    await app.keyboard.press('r');
    const rename = app.getByRole('textbox', { name: 'Session title' });
    await expect(rename).toBeFocused();
    await rename.fill('Stack notes');
    await rename.press('Enter');
    const row = session(app, 'Stack notes');
    await expect(row).toBeFocused();

    await app.keyboard.press('e');
    await expect(row).toHaveCount(0);
    await app.keyboard.press('Control+z');
    await expect(row).toBeVisible();
  });

  test('U marks the focused session unread, and it stays so when he leaves it', async ({ app }) => {
    await openSession(app, CONTRACT);
    const row = session(app, CONTRACT);
    await expect(row).toHaveAttribute('data-mark', 'none');
    await row.focus();
    await app.keyboard.press('u');
    await expect(row).toHaveAttribute('data-mark', 'unread');
    await botRow(app, 'Sentinel').click();
    await botRow(app, 'Orbit').click();
    await expect(row).toHaveAttribute('data-mark', 'unread');
  });

  test('P pins the focused bot, and unpins it', async ({ app }) => {
    const first = app.getByRole('region', { name: 'Bots' }).getByRole('button').first();
    await botRow(app, 'Civic').focus();
    await app.keyboard.press('p');
    await expect(first).toHaveAccessibleName(/^Civic\./);
    await expect(botRow(app, 'Civic')).toBeFocused();
    await app.keyboard.press('p');
    await expect(first).toHaveAccessibleName(/^Orbit\./);
    await expect(botRow(app, 'Civic')).toBeFocused();
  });

  test('a letter does not act in a field', async ({ app }) => {
    const filter = sessions(app).getByRole('textbox', { name: 'Filter sessions' });
    await filter.focus();
    await app.keyboard.type('jkceurp?');
    await expect(filter).toHaveValue('jkceurp?');
    await expect(sheet(app)).toHaveCount(0);

    await filter.fill('');
    await openSession(app, WORKING);
    await field(app).focus();
    await app.keyboard.type('tr/?axw1');
    await expect(field(app)).toHaveValue('tr/?axw1');
    await expect(app.getByRole('list', { name: 'Running tasks' })).toHaveCount(0);
    await expect(app.getByRole('textbox', { name: 'Session title' })).toHaveCount(0);
  });
});

test.describe('in a chat', () => {
  test('/ and ⌘L go to the composer, and in a chat no other letter does', async ({ app }) => {
    await openSession(app, CONTRACT);
    await app.keyboard.press('h');
    await expect(field(app)).not.toBeFocused();
    await app.keyboard.press('/');
    await expect(field(app)).toBeFocused();
    await expect(field(app)).toHaveValue('');
    await rest(app);
    await app.keyboard.press('Control+l');
    await expect(field(app)).toBeFocused();
  });

  test('Esc stops the turn, also while he types', async ({ app }) => {
    await openSession(app, WORKING);
    const stop = main(app).getByRole('button', { name: 'Stop', exact: true });
    await expect(stop).toBeVisible();
    await field(app).fill('half a thought');
    await app.keyboard.press('Escape');
    await expect(field(app)).toHaveAttribute('placeholder', 'Message Orbit');
    await expect(field(app)).toHaveValue('half a thought');
  });

  test('⇧⌘M, ⇧⌘E and ⇧⌘A open the one drop-down, ⌘U the file chooser', async ({ app }) => {
    await openSession(app, CONTRACT);
    // Listened for from here: a chooser that opens right after the listener is added can be missed.
    const chooser = app.waitForEvent('filechooser');
    const dropDown = app.getByRole('dialog', { name: CONTROLS, exact: true });
    const effort = dropDown.getByRole('radiogroup', { name: 'Effort' }).getByRole('radio', { checked: true });
    // The effort has its part, and its key, once the list has said the model's levels.
    await expect(app.getByTitle(CONTROLS, { exact: true }).locator('.lvl')).toBeVisible();
    await app.keyboard.press('Control+Shift+M');
    await expect(dropDown.getByRole('textbox')).toBeFocused();
    await app.keyboard.press('Control+Shift+E');
    await expect(effort).toBeFocused();
    await expect(dropDown).toHaveCount(1);
    await app.keyboard.press('Escape');
    await expect(dropDown).toHaveCount(0);

    await app.keyboard.press('Control+u');
    await chooser;
  });

  test('the sheet and the finder have ⇧⌘E, and no bare letter is a command in the drop-down', async ({
    app,
  }) => {
    await openSession(app, CONTRACT);
    // The finder offers what is on screen when it opens.
    await expect(app.getByTitle(CONTROLS, { exact: true }).locator('.lvl')).toBeVisible();
    await app.keyboard.press('Control+/');
    await expect(sheet(app).locator('.help-r', { hasText: 'Change the effort' })).toContainText('E');
    await app.keyboard.press('Escape');

    await app.keyboard.press('Control+k');
    const finder = app.getByRole('dialog', { name: 'Search' });
    await app.keyboard.type('change the effort');
    await expect(finder.getByRole('option').first()).toContainText('Change the effort');
    await app.keyboard.press('Enter');
    const dropDown = app.getByRole('dialog', { name: CONTROLS, exact: true });
    const effort = dropDown.getByRole('radiogroup', { name: 'Effort' }).getByRole('radio', { checked: true });
    await expect(effort).toBeFocused();

    // R renames the session when the drop-down is not there.
    await app.keyboard.press('r');
    await expect(app.getByRole('textbox', { name: 'Session title' })).toHaveCount(0);
    await expect(effort).toBeFocused();
  });

  test('T opens the running tasks, ⌘↓ goes to the newest message, R renames', async ({ app }) => {
    await openSession(app, WORKING);
    await app.keyboard.press('t');
    const tasks = app.getByRole('list', { name: 'Running tasks' });
    await expect(tasks.getByRole('listitem').first()).toBeFocused();
    await app.keyboard.press('Escape');
    await expect(tasks).toHaveCount(0);

    await openSession(app, CONTRACT);
    await app.keyboard.press('r');
    await expect(app.getByRole('textbox', { name: 'Session title' })).toBeFocused();
    await app.keyboard.press('Escape');
    await rest(app);

    await botRow(app, 'Orbit').click();
    await rest(app);
    // Low enough for the history not to fit.
    await app.setViewportSize({ width: 1440, height: 420 });
    const scroller = main(app).locator('.scroll');
    const fromEnd = () => scroller.evaluate((n) => n.scrollHeight - n.scrollTop - n.clientHeight);
    // It stays at the end through the resize, a frame later. A move up before that is no move.
    await expect.poll(() => scroller.evaluate((n) => n.scrollTop)).toBeGreaterThan(50);
    await expect.poll(fromEnd).toBeLessThan(2);
    await scroller.evaluate((n) => (n.scrollTop = 0));
    await expect.poll(fromEnd).toBeGreaterThan(50);
    await app.keyboard.press('Control+ArrowDown');
    await expect.poll(fromEnd).toBeLessThan(2);
  });
});

test.describe('when a chat needs him', () => {
  const approval = (app: Page) => app.getByRole('group', { name: 'Approval waiting for you' });
  const question = (app: Page) => app.getByRole('group', { name: 'Question waiting for you' });
  const receipt = (app: Page) => main(app).locator('.row.receipt').last();

  /** ⌘J goes round the chats that need him: the question of Juno, then the approval. */
  async function toQuestion(app: Page) {
    await app.keyboard.press('Control+j');
    await expect(question(app)).toBeVisible();
    await rest(app);
  }
  async function toApproval(app: Page) {
    await toQuestion(app);
    await app.keyboard.press('Control+j');
    await expect(approval(app)).toBeVisible();
    await rest(app);
  }

  test('⌘J goes to the next chat that needs him, round and round', async ({ app }) => {
    await toApproval(app);
    await expect(heading(app)).toContainText('MER-377');
    await app.keyboard.press('Control+j');
    await expect(question(app)).toBeVisible();
    await expect(heading(app)).toHaveText('Juno');
  });

  for (const [keys, says] of [
    ['a', 'Allowed once'],
    ['Shift+A', 'Allowed in this session'],
    ['x', 'Denied'],
  ] as const) {
    test(`${keys} answers the approval card`, async ({ app }) => {
      await toApproval(app);
      await app.keyboard.press(keys);
      await expect(approval(app)).toBeHidden();
      await expect(receipt(app)).toContainText(says);
    });
  }

  test('a number picks an answer', async ({ app }) => {
    await toQuestion(app);
    const second = await question(app).getByRole('button').nth(1).textContent();
    await app.keyboard.press('2');
    await expect(question(app)).toBeHidden();
    await expect(receipt(app)).toContainText(`Answered: ${second}`);
  });

  test('W opens his own words', async ({ app }) => {
    await toQuestion(app);
    await app.keyboard.press('w');
    await expect(field(app)).toBeFocused();
    await expect(field(app)).toHaveValue('');
    await expect(field(app)).toHaveAttribute('placeholder', 'Another answer');
  });
});

test.describe('the help sheet', () => {
  const groups = (app: Page) => sheet(app).getByRole('heading', { level: 3 });

  test('? opens it with the group of where he is first and marked', async ({ app }) => {
    await openSession(app, CONTRACT);
    await app.keyboard.press('?');
    await expect(groups(app).first()).toHaveText('In a chat · where you are');
    await expect(groups(app)).toHaveCount(5);
    await app.keyboard.press('Escape');
    await expect(sheet(app)).toHaveCount(0);

    await session(app, STACK).focus();
    await app.keyboard.press('?');
    await expect(groups(app).first()).toHaveText('Lists: bots and sessions · where you are');
    await expect(groups(app).nth(1)).toHaveText('Everywhere');
    await app.keyboard.press('?');
    await expect(sheet(app)).toHaveCount(0);
    await expect(session(app, STACK)).toBeFocused();
  });

  test('⌘/ opens it from the composer, and no key acts under it', async ({ app }) => {
    await openSession(app, CONTRACT);
    await field(app).focus();
    await app.keyboard.press('Control+/');
    await expect(groups(app).first()).toHaveText('Composer · where you are');
    await app.keyboard.press('r');
    await app.keyboard.press('Control+b');
    await expect(app.getByRole('textbox', { name: 'Session title' })).toHaveCount(0);
    await app.keyboard.press('Escape');
    await expect(sheet(app)).toHaveCount(0);
    await expect(field(app)).toBeFocused();
  });

  test('a card that waits puts its group first', async ({ app }) => {
    await app.keyboard.press('Control+j');
    await expect(app.getByRole('group', { name: 'Question waiting for you' })).toBeVisible();
    await rest(app);
    await app.keyboard.press('?');
    await expect(groups(app).first()).toHaveText('When a chat needs you · where you are');
  });
});

test.describe('the composer', () => {
  test('↑ in an empty field edits the last queued message', async ({ app }) => {
    await openSession(app, WORKING);
    await field(app).fill('first');
    await field(app).press('Control+Enter');
    await field(app).fill('second');
    await field(app).press('Control+Enter');
    await expect(app.getByRole('group', { name: 'Queued messages' })).toContainText('second');
    await field(app).press('ArrowUp');
    await expect(field(app)).toHaveValue('second');
  });
});
