// The movement of the signs and of the rows, read frame by frame.
import type { Page } from '@playwright/test';
import type { Mark } from '../src/core/types';
import { botRow, expect, test } from './harness';
import { changeRoster } from './marks';

const BOT = 'civic';
/** The capsule on an avatar of 40 px, at rest in each state. */
const WIDTH: Record<Mark, number> = { none: 0, unread: 11, needsYou: 15, working: 24 };
const HEIGHT: Record<Mark, number> = { none: 0, unread: 11, needsYou: 15, working: 15 };
const STATE: Record<Mark, string> = { none: 'none', unread: 'unread', needsYou: 'needs', working: 'work' };
/** The hole in the picture is this much wider: 2 px on each side. */
const GAP = 4;

interface Frame {
  width: number;
  height: number;
  /** Of the hole in the picture. */
  hole: number;
  /** The right edge of the capsule in the avatar. It never moves while there is a sign. */
  right: number;
  colour: string;
  /** How far the row is drawn from its place. */
  shift: number;
}

/** Reads the sign of the bot and its row in every frame, from now until `read` is called. */
async function watch(page: Page, bot = BOT) {
  await page.evaluate((id) => {
    const row = document.querySelector<HTMLElement>(`[data-bot="${id}"]`)!;
    const face = row.querySelector('.face')!;
    const cap = face.querySelector('.capsule')!;
    const hole = face.querySelector('mask g rect')!;
    const frames: Frame[] = [];
    let on = true;
    const tick = () => {
      const [at, own] = [cap.getBoundingClientRect(), face.getBoundingClientRect()];
      frames.push({
        width: at.width,
        height: at.height,
        hole: parseFloat(getComputedStyle(hole).width),
        right: at.right - own.left,
        colour: getComputedStyle(cap).fill,
        shift: new DOMMatrixReadOnly(getComputedStyle(row).transform).m42,
      });
      if (on) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    Object.assign(window, { stopWatch: () => ((on = false), frames) });
  }, bot);
  return () => page.evaluate('stopWatch()') as Promise<Frame[]>;
}

/** Everything but the endless breath of the dots has come to rest. */
const rest = (page: Page) =>
  page.waitForFunction(() =>
    document.getAnimations().every((one) => {
      const timing = one.effect!.getComputedTiming();
      return timing.iterations === Infinity || one.playState === 'finished';
    }),
  );

const distinct = <T>(all: T[]) => all.filter((one, i) => i === 0 || one !== all[i - 1]);

/** The numbers go one way only, from the first to the last, and through `between` places at least. */
function expectOneWay(all: number[], what: string, between = 3) {
  const steps = distinct(all.map((n) => Math.round(n * 100) / 100));
  const way = Math.sign(steps.at(-1)! - steps[0]!);
  const back = steps.some((n, i) => i > 0 && (n - steps[i - 1]!) * way < -0.05);
  expect(back, `${what}: ${steps.join(' ')}`).toBe(false);
  expect(steps.length - 2, `${what}: ${steps.join(' ')}`).toBeGreaterThanOrEqual(between);
}

const expectSign = (page: Page, state: string) =>
  expect(page.locator(`[data-bot="${BOT}"] .face`)).toHaveAttribute('data-st', state);

test.beforeEach(async ({ app }) => {
  // The rows of the list and the signs in them, without the chat of the bot beside them.
  await botRow(app, 'Juno').click();
});

test('every change of a sign is one movement, with one colour', async ({ page, app, core }) => {
  const roster = await changeRoster(page, core);
  await app.reload();
  await expect(app.locator(`[data-bot="${BOT}"] image`)).toHaveCount(1);
  // Every pair of states, each after the one before.
  const way: Mark[] = [
    ...(['none', 'working', 'none', 'unread', 'none', 'needsYou', 'none'] as const),
    ...(['working', 'unread', 'working', 'needsYou', 'working'] as const),
    ...(['needsYou', 'unread', 'needsYou'] as const),
  ];
  roster.mark(BOT, way[0]!);
  await rest(page);
  for (const [i, to] of way.slice(1).entries()) {
    const from = way[i]!;
    const what = `${from} to ${to}`;
    const read = await watch(page);
    roster.mark(BOT, to);
    await expectSign(app, STATE[to]);
    await rest(page);
    const frames = await read();
    expect(frames[0]!.width, what).toBeCloseTo(WIDTH[from], 1);
    expect(frames.at(-1)!.width, what).toBeCloseTo(WIDTH[to], 1);
    expect(frames[0]!.height, what).toBeCloseTo(HEIGHT[from], 1);
    expect(frames.at(-1)!.height, what).toBeCloseTo(HEIGHT[to], 1);
    expectOneWay(frames.map((f) => f.width), what);
    expectOneWay(frames.map((f) => f.hole), `${what}, the hole`);
    // The colour changes at once: there are two at most, and no mix.
    expect(distinct(frames.map((f) => f.colour)).length, what).toBeLessThanOrEqual(2);
    if (from !== 'none' && to !== 'none') {
      for (const f of frames) {
        expect(f.right, what).toBeCloseTo(43, 0);
        expect(f.hole - f.width, what).toBeCloseTo(GAP, 1);
      }
    }
  }
});

test('a change during another goes on from where the sign is', async ({ page, app, core }) => {
  const roster = await changeRoster(page, core);
  await app.reload();
  await expect(app.locator(`[data-bot="${BOT}"] image`)).toHaveCount(1);
  roster.mark(BOT, 'needsYou');
  await rest(page);
  const read = await watch(page);
  roster.mark(BOT, 'working');
  await page.waitForFunction(
    ([id, least]) =>
      document.querySelector(`[data-bot="${id}"] .capsule`)!.getBoundingClientRect().width > least,
    [BOT, WIDTH.needsYou + 1] as const,
  );
  roster.mark(BOT, 'unread');
  await expectSign(app, STATE.unread);
  await rest(page);
  const widths = (await read()).map((f) => f.width);
  const top = widths.indexOf(Math.max(...widths));
  expectOneWay(widths.slice(0, top + 1), 'to working', 0);
  expectOneWay(widths.slice(top), 'to unread');
  // Where the second starts, there is no jump: no step is larger than the largest of a whole change.
  const steps = widths.slice(1).map((w, i) => Math.abs(w - widths[i]!));
  expect(Math.max(...steps), widths.map((w) => w.toFixed(1)).join(' ')).toBeLessThan(6);
  expect(widths.at(-1)).toBeCloseTo(WIDTH.unread, 1);
});

test('a bot that moves up slides there with its sign, also when another follows', async ({
  page,
  app,
  core,
}) => {
  const roster = await changeRoster(page, core);
  await app.reload();
  await expect(app.locator('[data-bot] image')).toHaveCount(8);
  await rest(page);
  const placeOf = (id: string) =>
    app.locator('[data-bot]').evaluateAll((all, one) => {
      return all.findIndex((row) => (row as HTMLElement).dataset.bot === one);
    }, id);
  expect(await placeOf(BOT)).toBeGreaterThan(1);

  const read = await watch(page);
  roster.mark(BOT, 'unread', true);
  await expect.poll(() => placeOf(BOT)).toBe(0);
  // Another bot takes the first place while this one is on its way: it turns back from there.
  roster.mark('juno', 'unread', true);
  await expect.poll(() => placeOf(BOT)).toBe(1);
  await rest(page);
  const frames = await read();
  const tile = (await botRow(app, 'Orbit').boundingBox())!.height;
  const shifts = frames.map((f) => f.shift);
  expect(Math.max(...shifts)).toBeGreaterThan(tile);
  expect(shifts.at(-1)).toBe(0);
  expect(distinct(shifts.map(Math.round)).length).toBeGreaterThan(5);
  // The sign moves with the row, in the same frames.
  expectOneWay(frames.map((f) => f.width), 'the sign on the way');
});

test('with reduced motion nothing moves, and the dots stand still', async ({ page, app, core }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const roster = await changeRoster(page, core);
  await app.reload();
  await expect(app.locator('[data-bot] image')).toHaveCount(8);
  const read = await watch(page);
  for (const mark of ['working', 'unread', 'needsYou', 'working'] as const) {
    roster.mark(BOT, mark, true);
    await expect
      .poll(() => app.locator(`[data-bot="${BOT}"] .capsule`).evaluate((n) => n.getBoundingClientRect().width))
      .toBeCloseTo(WIDTH[mark], 1);
  }
  const frames = await read();
  const seen = new Set(frames.map((f) => Math.round(f.width)));
  expect([...seen].every((width) => Object.values(WIDTH).includes(width)), [...seen].join(' ')).toBe(true);
  expect(frames.every((f) => f.shift === 0)).toBe(true);
  expect(await app.evaluate(() => document.getAnimations().length)).toBe(0);
});
