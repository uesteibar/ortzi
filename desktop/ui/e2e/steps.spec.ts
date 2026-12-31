// What a turn does: the status line, every step of the turn over it, and the line that stays.
import type { Page } from '@playwright/test';
import type { Item, StatusLine, Step } from '../src/core/types';
import { botRow, expect, test } from './harness';
import { box, main, pressInPlace, replies, reply, scroller, staged, toEnd } from './staged';

/** A turn of the fixture with every kind of step takes twelve seconds. */
const TURN = { timeout: 25_000 };

const status = (page: Page) => main(page).locator('.status');
const stays = (page: Page) => main(page).locator('.steps-h');
const list = (page: Page) => main(page).locator('.steps-in');
const step = (page: Page, line: string) => main(page).locator('.step', { hasText: line });
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });

function ran(number: number, more: Partial<Step> = {}): Step {
  const command = `make part-${number}`;
  return {
    id: `call_${number}`,
    command: true,
    line: command,
    text: null,
    textCut: false,
    startedMs: 1_000 * number,
    endedMs: 1_000 * number + 12_000,
    failed: false,
    ...more,
  };
}
const many = (count: number) => Array.from({ length: count }, (_, i) => ran(i));

/** A running turn: these steps are over, and one more runs. */
function running(over: number): StatusLine {
  const now = ran(over, { endedMs: null, startedMs: Date.now() - 5_000 });
  return {
    text: now.line,
    command: true,
    openText: 'Running a command',
    startedAtMs: Date.now() - 65_000,
    steps: [...many(over), now],
  };
}

const worked = (steps: Step[]): Item => ({
  id: 'worked',
  timeMs: 0,
  body: { type: 'worked', line: `Worked for 2m 18s · ${steps.length} steps`, steps },
});

/** All of the steps and their line are inside the view of the conversation. */
async function insideTheView(page: Page) {
  const [view, block] = [await box(scroller(page)), await box(main(page).locator('.steps'))];
  expect(block.y).toBeGreaterThanOrEqual(view.y - 1);
  expect(block.y + block.height).toBeLessThanOrEqual(view.y + view.height + 1);
}

test('the line says what runs now, and one press shows all that the turn did', async ({ app }) => {
  await botRow(app, 'Civic').click();
  await expect(app.getByRole('heading', { name: 'Civic' })).toBeVisible();
  await field(app).fill('work');
  await field(app).press('Enter');
  await expect(status(app)).toContainText('git status --short', TURN);
  await expect(status(app).locator('.cmd')).toHaveCount(1);
  const { height } = await box(status(app));
  expect(height).toBe(30);
  await expect(status(app)).toHaveAttribute('aria-expanded', 'false');

  await status(app).click();
  await expect(status(app)).toHaveAttribute('aria-expanded', 'true');
  await expect(status(app)).toContainText('Running a command');

  // The answer is there, and the list that he opened stays open over it.
  await expect(stays(app)).toHaveText('Worked for 12s · 8 steps', TURN);
  await expect(status(app)).toHaveCount(0);
  await expect(stays(app)).toHaveAttribute('aria-expanded', 'true');
  await expect(main(app).locator('.step')).toHaveCount(8);
  const answer = main(app).getByText('The reorder route skipped');
  expect((await box(stays(app))).y).toBeLessThan((await box(answer)).y);
  // The failed one has a cross, and a good one has no sign.
  await expect(main(app).locator('.step .lucide')).toHaveCount(1);
  await expect(app.getByRole('button', { name: /, failed, \d+s$/ })).toHaveCount(1);

  await stays(app).click();
  await expect(stays(app)).toHaveAttribute('aria-expanded', 'false');
  await expect(main(app).locator('.step')).toHaveCount(0);
});

test('a line of the history opens with the keys, and a command is there to copy', async ({ app, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await botRow(app, 'Orbit').click();
  await app.getByRole('complementary', { name: 'Sessions' }).getByText('Bug bash').click();
  await expect(stays(app)).toHaveText('Worked for 2m 18s · 9 steps');
  await stays(app).focus();
  await app.keyboard.press('Enter');
  await expect(stays(app)).toHaveAttribute('aria-expanded', 'true');
  await expect(main(app).locator('.step')).toHaveCount(9);

  const wide = main(app).locator('.step', { hasText: 'cargo test --workspace' });
  await wide.focus();
  await app.keyboard.press('Space');
  const whole = main(app).getByRole('group', { name: 'Whole text' });
  await expect(whole).toContainText('\ngrep -c');
  await whole.evaluate((node) => window.getSelection()!.selectAllChildren(node));
  await app.keyboard.press('ControlOrMeta+c');
  const copied = await app.evaluate(() => navigator.clipboard.readText());
  expect(copied).toBe(await whole.textContent());
  await app.evaluate(() => window.getSelection()!.removeAllRanges());

  // Closed, the steps are out of the way of the keys.
  await stays(app).click();
  await stays(app).focus();
  await app.keyboard.press('Shift+Tab');
  await expect(main(app).locator('.steps-in')).toHaveCount(0);
});

for (const [width, height] of [[1280, 800], [900, 600]] as const) {
  test(`sixty steps open over the line and stay in a window of ${width}x${height}`, async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    await page.setViewportSize({ width, height });
    const change = await staged(page, site, core, replies('before', 30), running(59));
    await expect(status(page)).toBeInViewport();
    await pressInPlace(page, status(page));
    await expect(status(page)).toHaveAttribute('aria-expanded', 'true');
    const open = await box(list(page));
    expect(open.height).toBeCloseTo(Math.min(340, height * 0.42), 0);
    await insideTheView(page);
    await expect(step(page, 'make part-59')).toBeInViewport();
    await expect(step(page, 'make part-0')).not.toBeInViewport();

    // It follows what comes next while he is at its end.
    const before = await box(status(page));
    const more = (number: number) => change({ type: 'stepsChanged', steps: [ran(number)] });
    more(60);
    await expect(step(page, 'make part-60')).toBeInViewport();
    expect((await box(status(page))).y).toBeCloseTo(before.y, 0);

    // He reads further up in it: what comes does not move him.
    await list(page).hover();
    await page.mouse.wheel(0, -600);
    await expect(step(page, 'make part-60')).not.toBeInViewport();
    await page.waitForTimeout(200);
    const at = await list(page).evaluate((node) => node.scrollTop);
    more(61);
    await expect(main(page).locator('.step')).toHaveCount(62);
    expect(await list(page).evaluate((node) => node.scrollTop)).toBe(at);

    await pressInPlace(page, status(page));
    await expect(status(page)).toHaveAttribute('aria-expanded', 'false');
    expect(await toEnd(page)).toBeLessThan(1);
  });
}

/** Scrolls until the line that stays has so much of the view over it. */
const leaves = (page: Page, room: number) =>
  scroller(page).evaluate(async (node, over) => {
    const above = () => {
      const line = document.querySelector('.steps-h')?.getBoundingClientRect().top ?? 1e4;
      return line - node.getBoundingClientRect().top;
    };
    node.scrollTop = 0;
    do {
      await new Promise(requestAnimationFrame);
      node.scrollTop += Math.min(200, above() - over);
      await new Promise(requestAnimationFrame);
    } while (above() > over + 1);
  }, room);

for (const [where, after] of [['at the end', 0], ['further up', 30]] as const) {
  test(`${where}, the line shakes in no frame while the steps open and close`, async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    const items = [...replies('before', 30), worked(many(20)), ...replies('after', after)];
    await staged(page, site, core, items);
    await expect(main(page).getByText(after ? 'Short after 29.' : 'Short before 29.')).toBeInViewport();
    if (after) await leaves(page, 400);
    for (const open of ['true', 'false']) {
      const { x, y } = await box(stays(page));
      const seen = page.evaluate(async () => {
        const places: number[] = [];
        const until = performance.now() + 600;
        const line = document.querySelector('.steps-h')!;
        while (performance.now() < until) {
          await new Promise(requestAnimationFrame);
          // The last observer of a frame sees what is painted. Between two frames an animation is
          // further than what anybody saw.
          await new Promise<void>((done) => {
            new ResizeObserver((_, observer) => {
              observer.disconnect();
              places.push(line.getBoundingClientRect().top);
              done();
            }).observe(line);
          });
        }
        return places;
      });
      await page.mouse.click(x + 40, y + 12);
      const places = await seen;
      await expect(stays(page)).toHaveAttribute('aria-expanded', open);
      // The view scrolls by whole pixels.
      expect(Math.max(...places) - Math.min(...places)).toBeLessThan(1.5);
    }
  });
}

test('PageUp goes up also while the steps still open', async ({ page, site, core, problems }) => {
  void problems;
  await staged(page, site, core, [...replies('before', 60), worked(many(20)), ...replies('after', 30)]);
  await expect(main(page).getByText('Short after 29.')).toBeInViewport();
  await leaves(page, 200);
  const top = () => scroller(page).evaluate((node) => node.scrollTop);
  const { x, y } = await box(stays(page));
  await page.mouse.click(x + 40, y + 12);
  const [from, { height }] = [await top(), await box(scroller(page))];
  await page.keyboard.press('PageUp');
  await page.waitForTimeout(1_200);
  expect(await top()).toBeLessThan(from - height / 2);
});

test('with little room over the line the list is lower, and nothing leaves the view', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await page.setViewportSize({ width: 900, height: 600 });
  const items = [...replies('before', 20), worked(many(60)), ...replies('after', 40)];
  await staged(page, site, core, items);
  for (const room of [300, 160, 100]) {
    await leaves(page, room);
    await pressInPlace(page, stays(page));
    await expect(stays(page)).toHaveAttribute('aria-expanded', 'true');
    await insideTheView(page);
    expect((await box(list(page))).height).toBeLessThanOrEqual(room);
    await expect(step(page, 'make part-59')).toBeInViewport();
    await pressInPlace(page, stays(page));
  }
  // Under the edge of the view the line gives way, for three steps.
  await leaves(page, 20);
  await stays(page).click();
  await page.waitForTimeout(500);
  await insideTheView(page);
  await expect(step(page, 'make part-59')).toBeInViewport();
});

test('the whole text of a step opens in the view, and says when it is cut', async ({ page, site, core, problems }) => {
  void problems;
  await page.setViewportSize({ width: 900, height: 600 });
  const long = Array.from({ length: 80 }, (_, i) => `echo ${i}`).join('\n');
  const steps = [...many(6), ran(6, { text: long, textCut: true })];
  await staged(page, site, core, [
    ...replies('before', 30),
    worked(steps),
    reply('last', 'All of it is done.'),
  ]);
  await pressInPlace(page, stays(page));
  await step(page, 'make part-6').click();
  const whole = main(page).getByRole('group', { name: 'Whole text' });
  await expect(whole).toContainText('echo 79');
  expect((await box(whole)).height).toBe(200);
  await expect(main(page).getByText('Only the start is shown')).toBeInViewport();
  await insideTheView(page);

  // Another step says all of itself.
  await step(page, 'make part-2').click();
  await expect(main(page).locator('.step-f')).toHaveCount(2);
  await expect(main(page).locator('.step-f').first()).toHaveText('make part-2');
});

test('what he opened stays open when the answer comes, and out of sight', async ({ page, site, core, problems }) => {
  void problems;
  const change = await staged(page, site, core, replies('before', 30), running(8));
  await pressInPlace(page, status(page));
  await step(page, 'make part-3').click();
  await expect(main(page).locator('.step-f')).toHaveText('make part-3');
  await status(page).focus();

  change({ type: 'itemAdded', item: reply('last', 'All of it is done.') });
  change({ type: 'itemsInserted', items: [worked(many(9))], beforeItemId: 'last' });
  // Never two lists of one turn, also before the status line goes.
  await expect(stays(page)).toHaveCount(1);
  await expect(status(page)).toHaveCount(0);
  await expect(main(page).locator('.steps')).toHaveCount(1);
  change({ type: 'statusChanged', status: null });

  await expect(stays(page)).toHaveAttribute('aria-expanded', 'true');
  await expect(stays(page)).toBeFocused();
  await expect(main(page).locator('.step-f')).toHaveText('make part-3');
  await expect(main(page).getByText('All of it is done.')).toBeInViewport();

  await scroller(page).evaluate((node) => (node.scrollTop = 0));
  await expect(stays(page)).toHaveCount(0);
  await main(page).getByRole('button', { name: /^Go to bottom/ }).click();
  await expect(stays(page)).toHaveAttribute('aria-expanded', 'true');
  await expect(main(page).locator('.step-f')).toHaveText('make part-3');
});

test('a screen reader hears the line and not its time, and no step as it comes', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const change = await staged(page, site, core, replies('before', 3), running(2));
  const line = main(page).getByRole('button', { name: 'make part-2', exact: true });
  await expect(line).toHaveAttribute('aria-expanded', 'false');
  await line.click();
  await expect(main(page).getByRole('button', { name: 'Running a command', exact: true })).toBeVisible();
  await expect(main(page).getByRole('button', { name: 'make part-1, 12s', exact: true })).toBeVisible();
  await expect(main(page).getByRole('button', { name: 'make part-2, running', exact: true })).toBeVisible();
  change({ type: 'stepsChanged', steps: [ran(3, { failed: true })] });
  await expect(main(page).getByRole('button', { name: 'make part-3, failed, 12s', exact: true })).toBeVisible();
  // The list of the messages is a log that says nothing by itself.
  const speaks = ['[aria-live]', '[role=status]', '[role=log]'].map((area) => `${area}:not([aria-live=off]) *`);
  await expect(page.locator(speaks.join()).filter({ hasText: 'make part' })).toHaveCount(0);
});

test('without motion the steps are there at once', async ({ page, site, core, problems }) => {
  void problems;
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await staged(page, site, core, replies('before', 30), running(20));
  await status(page).click();
  const heights = await page.evaluate(async () => {
    const seen: number[] = [];
    for (let i = 0; i < 6; i++) {
      await new Promise(requestAnimationFrame);
      seen.push(document.querySelector('.steps-l')!.getBoundingClientRect().height);
    }
    return seen;
  });
  expect(new Set(heights.slice(1)).size).toBe(1);
  expect(heights.at(-1)).toBeGreaterThan(300);
});
