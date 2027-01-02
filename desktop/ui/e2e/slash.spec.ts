// "/" at the start of a message lists the skills of the bot. The fixture's are made up.
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

/** Of the thirteen that a "/" alone lists, the most used first. */
const FIRST = 'weekly-review';
const SECOND = 'meeting-notes';
const LAST = 'sketch-idea';
const ROWS = 13;
const RUNNING = 'MER-378';

const main = (app: Page) => app.getByRole('main');
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const list = (app: Page) => app.getByRole('listbox', { name: 'Skills' });
const options = (app: Page) => list(app).getByRole('option');
const option = (app: Page, name: string) => options(app).filter({ hasText: `/${name}` });
const chosen = (app: Page) => list(app).getByRole('option', { selected: true });
const bubbles = (app: Page) => main(app).locator('.bubble');

async function openCivic(app: Page) {
  await botRow(app, 'Civic').click();
  await expect(main(app).getByRole('heading', { level: 1 })).toHaveText('Civic');
  await field(app).click();
}

/** A session whose turn runs. */
async function openRunning(app: Page) {
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .locator('.srow[data-session]', { hasText: RUNNING })
    .click();
  await expect(field(app)).toHaveAttribute('placeholder', 'Steer Orbit while it works');
  await field(app).click();
}

/** On screen for real: the point in its middle is its own, not clipped and not covered. */
const seen = (row: Locator) =>
  expect
    .poll(() =>
      row.evaluate((node) => {
        const { x, y, width, height } = node.getBoundingClientRect();
        return node.contains(document.elementFromPoint(x + width / 2, y + height / 2));
      }),
    )
    .toBe(true);

/** The first and the last row that the list shows whole. */
async function seenToItsEnds(app: Page) {
  await expect(options(app)).toHaveCount(ROWS);
  const shown = await list(app).evaluate((node) => {
    const box = node.getBoundingClientRect();
    const rows = [...node.querySelectorAll('[role=option]')];
    const whole = rows.flatMap((row, i) => {
      const { top, bottom } = row.getBoundingClientRect();
      return top >= box.top && bottom <= box.bottom + 0.5 ? [i] : [];
    });
    return { first: whole[0]!, last: whole.at(-1)!, top: box.top, bottom: box.bottom };
  });
  await seen(options(app).nth(shown.first));
  await seen(options(app).nth(shown.last));
  expect(shown.first).toBe(0);
  expect(shown.top).toBeGreaterThanOrEqual(0);
  expect(shown.bottom).toBeLessThanOrEqual((await field(app).boundingBox())!.y);
  return shown.last - shown.first + 1;
}

test('a "/" lists the skills over the composer, about eight in sight', async ({ app }) => {
  await openCivic(app);
  await field(app).fill('/');

  const inSight = await seenToItsEnds(app);

  expect(inSight).toBeGreaterThanOrEqual(8);
  expect(inSight).toBeLessThanOrEqual(10);
  await expect(options(app).first()).toHaveAccessibleName(
    `/${FIRST} Sum up the week and plan the next one`,
  );
  const composer = (await app.locator('.composer').boundingBox())!;
  // It grows into its place.
  await expect
    .poll(async () => {
      const box = (await app.locator('.slash').boundingBox())!;
      return Math.abs(box.width - composer.width) + Math.abs(box.x - composer.x);
    })
    .toBeLessThan(1);
});

test('the keys move the chosen row, which the field names', async ({ app }) => {
  await openCivic(app);
  await field(app).fill('/');
  await expect(chosen(app)).toContainText(FIRST);

  for (const [key, name] of [
    ['ArrowDown', SECOND],
    ['ArrowUp', FIRST],
    ['Control+n', SECOND],
    ['Control+p', FIRST],
    // It stops at the ends.
    ['ArrowUp', FIRST],
  ] as const) {
    await app.keyboard.press(key);
    await expect(chosen(app)).toContainText(name);
    const id = await chosen(app).getAttribute('id');
    await expect(field(app)).toHaveAttribute('aria-activedescendant', id!);
  }
  for (let i = 0; i < ROWS; i++) await app.keyboard.press('ArrowDown');
  await expect(chosen(app)).toContainText(LAST);
  await seen(chosen(app));
  // ⌃N did not start a new session.
  await expect(main(app).getByRole('heading', { level: 1 })).toHaveText('Civic');
});

for (const key of ['Enter', 'Tab']) {
  test(`${key} completes and does not send, and the next Enter sends`, async ({ app }) => {
    await openCivic(app);
    const before = await bubbles(app).count();
    // The list is up before the name is typed, so that its rows are those of an earlier letter.
    await field(app).pressSequentially('/');
    await expect(list(app)).toBeVisible();
    await field(app).pressSequentially('meet');
    // No wait for the rows of this name: the key is about what is in the field.
    await app.keyboard.press(key);

    await expect(field(app)).toHaveValue(`/${SECOND} `);
    await expect(field(app)).toBeFocused();
    await expect(list(app)).toHaveCount(0);
    expect(await bubbles(app).count()).toBe(before);

    await field(app).pressSequentially('of today');
    await app.keyboard.press('Enter');
    await expect(bubbles(app).last()).toHaveText(`/${SECOND} of today`);
    await expect(field(app)).toHaveValue('');
  });
}

test('Enter sends a name that is typed whole', async ({ app }) => {
  await openCivic(app);
  await field(app).pressSequentially('/proofread');
  await expect(chosen(app)).toContainText('proofread');

  await app.keyboard.press('Enter');

  await expect(bubbles(app).last()).toHaveText('/proofread');
  await expect(field(app)).toHaveValue('');
});

test('a search marks what matched, and a click completes and keeps the focus', async ({ app }) => {
  await openCivic(app);
  await field(app).fill('/notes');
  await expect(option(app, SECOND).locator('mark')).toHaveText('notes');

  await option(app, 'release-notes').click();

  await expect(field(app)).toHaveValue('/release-notes ');
  await expect(field(app)).toBeFocused();
  await expect(list(app)).toHaveCount(0);
});

test('Esc closes only the list, which stays closed until a new "/"', async ({ app }) => {
  await openCivic(app);
  await field(app).pressSequentially('/we');
  await expect(list(app)).toBeVisible();

  await app.keyboard.press('Escape');

  await expect(list(app)).toHaveCount(0);
  await expect(field(app)).toBeFocused();
  await expect(field(app)).toHaveValue('/we');
  await field(app).pressSequentially('ek');
  await expect(list(app)).toHaveCount(0);
  await field(app).fill('');
  await field(app).pressSequentially('/');
  await expect(list(app)).toBeVisible();
});

test('Esc with a turn closes the list and leaves the turn running', async ({ app }) => {
  await openRunning(app);
  await field(app).fill('/we');
  await expect(list(app)).toBeVisible();

  await app.keyboard.press('Escape');

  await expect(list(app)).toHaveCount(0);
  // A stop takes a round to show.
  await app.waitForTimeout(300);
  await expect(field(app)).toHaveAttribute('placeholder', 'Steer Orbit while it works');
  await expect(field(app)).toBeFocused();
  await expect(field(app)).toHaveValue('/we');
});

test('a path, a "/" in the middle and an unknown name have no list', async ({ app }) => {
  await openCivic(app);
  for (const text of ['/usr/bin', 'see /', '/nothing-of-this-name', '/proofread now']) {
    await field(app).fill('/');
    await expect(list(app)).toBeVisible();
    await field(app).fill(text);
    await expect(list(app)).toHaveCount(0);
  }
});

test('a draft lists the skills of its bot', async ({ app }) => {
  await openCivic(app);
  await app.keyboard.press('Alt+n');
  await expect(main(app).getByRole('heading', { level: 1 })).toHaveText('New session');
  await field(app).fill('/');

  await seenToItsEnds(app);
  await app.keyboard.press('Enter');

  await expect(field(app)).toHaveValue(`/${FIRST} `);
});

test('in the smallest window the list stays whole', async ({ app }) => {
  await app.setViewportSize({ width: 900, height: 600 }); // `minWidth` and `minHeight` of the app
  await openCivic(app);
  await field(app).fill('/');

  await seenToItsEnds(app);
});

test('a skill during a turn goes to the queue, and the composer says so', async ({ app }) => {
  await openRunning(app);
  await field(app).fill(`/${SECOND} of today`);

  await expect(app.getByRole('button', { name: 'Queue', exact: true })).toHaveClass('send');
  await expect(app.locator('.khint')).toHaveText('Waits for the turn to end');
  await app.keyboard.press('Enter');

  const queued = main(app).getByRole('group', { name: 'Queued messages' });
  await expect(queued).toContainText(`/${SECOND} of today`);
});

test('in the smallest window the composer still says that a skill waits', async ({ app }) => {
  await app.setViewportSize({ width: 900, height: 600 });
  await openRunning(app);
  await field(app).fill(`/${SECOND} of today`);

  const says = app.getByText('Waits for the turn to end', { exact: true });
  await expect(says).toBeVisible();
  // Whole, not cut short.
  expect(await says.evaluate((node) => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(0);
});

test('the keys of an input method are its own', async ({ app }) => {
  await openCivic(app);
  await field(app).fill('/meet');
  await expect(list(app)).toBeVisible();

  for (const key of ['Enter', 'Escape', 'ArrowDown']) {
    await field(app).dispatchEvent('keydown', { key, isComposing: true, bubbles: true });
  }

  await expect(field(app)).toHaveValue('/meet');
  await expect(list(app)).toBeVisible();
  await expect(chosen(app)).toContainText(SECOND);
});

test('a queued message that he edits has no list', async ({ app }) => {
  await openRunning(app);
  await app.getByRole('button', { name: 'Edit the queued message' }).click();
  await field(app).fill('/');

  await app.waitForTimeout(300);
  await expect(list(app)).toHaveCount(0);
});

test('a path during a turn still steers', async ({ app }) => {
  await openRunning(app);
  await field(app).fill('/usr/bin is a folder');

  await expect(app.getByRole('button', { name: 'Steer', exact: true })).toBeVisible();
});

test('a command that the gateway answers is one quiet line that opens', async ({ app }) => {
  await openCivic(app);
  await field(app).fill('/context');
  await app.keyboard.press('Enter');

  const line = main(app).getByRole('button', { name: /^\/context Context/ });
  await expect(line).toHaveAttribute('aria-expanded', 'false');
  await expect(bubbles(app).filter({ hasText: '/context' })).toHaveCount(0);
  await expect(main(app).getByText('System and tools')).toHaveCount(0);

  await line.click();

  await expect(line).toHaveAttribute('aria-expanded', 'true');
  await expect(main(app).getByText('System and tools')).toBeVisible();
});

test('a /compress is a quiet line that opens only once it is answered', async ({ app }) => {
  await openCivic(app);
  await field(app).fill('/compress');
  await app.keyboard.press('Enter');

  const line = main(app).getByRole('button', { name: /^\/compress/ });
  await expect(main(app).getByText('Compressing the chat')).toBeVisible();
  await expect(bubbles(app).filter({ hasText: '/compress' })).toHaveCount(0);
  // The press waits until the line stands still.
  await line.click();
  const unanswered = (await line.boundingBox())!;

  // What he types meanwhile waits, so the composer offers Queue alone.
  await field(app).fill('And then?');
  await expect(main(app).getByText('Waits for the turn to end')).toBeVisible();
  await expect(main(app).getByRole('button', { name: 'Steer' })).toHaveCount(0);
  await field(app).fill('');

  await expect(line).toHaveAccessibleName(/Compressed: 128 → 22 messages/);
  await expect(main(app).getByText('Compressing the chat')).toHaveCount(0);
  // The press before the answer opened nothing, and the row is as high as it was.
  await expect(line).toHaveAttribute('aria-expanded', 'false');
  const answered = (await line.boundingBox())!;
  expect(answered.height).toBe(unanswered.height);

  await line.click();
  await expect(main(app).getByText('Approx request size')).toBeVisible();
});
