// The quota of the AI providers: the meter at the foot of the bots, and the tally beside them.
import type { Locator, Page } from '@playwright/test';
import type { QuotaBlock } from '../../../core/bindings/ts/QuotaBlock';
import { botRow, bots, expect, test } from './harness';
import { installTauri } from './tauriFake';

const meter = (page: Page) => bots(page).getByRole('button', { name: /^Quota\./ });
const bars = (page: Page) => meter(page).locator('svg > *');
const panel = (page: Page) => page.getByRole('dialog', { name: 'Quota' });
const block = (page: Page, name: string) =>
  panel(page).getByRole('region', { name, exact: true });
/** The bots that share a login of Claude in the fixture. Vesta has one of its own. */
const SHARERS = 'Juno, Orbit, Sentinel, Civic, Ledger, Mirren, Tinker';
const SHARED = `Claude, ${SHARERS}`;
const OWN = 'Claude, Vesta';
const finder = (page: Page) => page.getByRole('dialog', { name: 'Search' });
const box = async (at: Locator) => (await at.boundingBox())!;
const asList = (page: Page) =>
  page.getByRole('button', { name: 'Show the bots as a list' }).click();

async function fromFinder(page: Page) {
  await page.keyboard.press('Control+k');
  await page.keyboard.type('Quota');
  await expect(finder(page).getByRole('option', { name: 'Quota', exact: true })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(finder(page)).toHaveCount(0);
  await expect(panel(page)).toBeVisible();
}

/** Nothing is drawn over any part of the panel, and all of it is in the window. */
async function expectOnTop(page: Page) {
  // It moves a little as it appears.
  await panel(page).evaluate((node) =>
    Promise.all(node.getAnimations().map((animation) => animation.finished)),
  );
  const covered = await panel(page).evaluate((node) => {
    const { left, right, top, bottom } = node.getBoundingClientRect();
    const found: string[] = [];
    for (let x = left + 14; x < right - 13; x += 20) {
      for (let y = top + 14; y < bottom - 13; y += 10) {
        const at = document.elementFromPoint(x, y);
        if (!at || !node.contains(at)) found.push(`${x},${y}: ${at?.className}`);
      }
    }
    return found;
  });
  expect(covered).toEqual([]);
}

/** The core's roster with another quota in it, made from its own. */
async function withQuota(page: Page, bridge: string, other: (own: QuotaBlock[]) => QuotaBlock[]) {
  await page.routeWebSocket(bridge, (socket) => {
    const core = socket.connectToServer();
    core.onMessage((message) => {
      const push = JSON.parse(String(message));
      if (push.event === 'roster') push.payload.quota = other(push.payload.quota);
      socket.send(JSON.stringify(push));
    });
  });
}

const live = (name: string, used: number): QuotaBlock => ({
  id: name,
  name,
  account: null,
  faces: [],
  moreFaces: 0,
  state: { type: 'live' },
  note: null,
  noteUntilMs: null,
  used,
  level: 'plain',
  limits: [
    { name: 'Week', used, strokes: 10, low: false, level: 'plain', out: false, resetsMs: null },
  ],
});

async function open(page: Page, site: string, core: string) {
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await expect(botRow(page, 'Orbit')).toBeVisible();
}

test('the meter has a bar for each login, and says what is used', async ({ app }) => {
  await expect(meter(app)).toHaveAccessibleName(
    `Quota. Claude ${SHARERS} 62 % used, Claude Vesta 91 % used, Codex Work 100 % used, ` +
      'Codex Home 48 % used, Gemini 84 % used, Mistral no reading, OpenCode Go no reading, ' +
      'Kimi no reading',
  );
  // Six at most: five with a reading and a dot.
  await expect(bars(app)).toHaveCount(6);
  await expect(meter(app).locator('g')).toHaveCount(5);
  const heights = await meter(app)
    .locator('[data-used]')
    .evaluateAll((all) => all.map((bar) => Number(bar.getAttribute('height'))));
  expect(heights[0]).toBeCloseTo(0.62 * 16);
  expect(heights[1]).toBeCloseTo(0.91 * 16);
  expect(heights[2]).toBe(16);
  expect(heights[4]).toBeCloseTo(0.84 * 16);
});

test('the tally opens on hover, and stays after a press until Esc', async ({ app }) => {
  await meter(app).hover();
  await expect(panel(app)).toBeVisible();
  await expectOnTop(app);
  // The pointer can go into it, and it goes when the pointer leaves.
  await block(app, SHARED).hover();
  await app.waitForTimeout(400);
  await expect(panel(app)).toBeVisible();
  await app.mouse.move(1000, 300);
  await expect(panel(app)).toHaveCount(0);

  await meter(app).click();
  await app.mouse.move(1000, 300);
  await app.waitForTimeout(400);
  await expect(panel(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(panel(app)).toHaveCount(0);

  await meter(app).click();
  await app.mouse.click(1000, 300);
  await expect(panel(app)).toHaveCount(0);
});

test('the keys open the tally, and Esc gives the focus back', async ({ app }) => {
  await meter(app).focus();
  await app.keyboard.press('Enter');
  await expect(panel(app)).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(panel(app)).toHaveCount(0);
  await expect(meter(app)).toBeFocused();
});

test('one panel of the rail is open at a time', async ({ app }) => {
  await app.getByRole('button', { name: 'Pinned', exact: true }).click();
  await expect(app.getByRole('dialog', { name: 'Pinned' })).toBeVisible();
  await meter(app).click();
  await expect(app.getByRole('dialog', { name: 'Pinned' })).toHaveCount(0);
  await expect(panel(app)).toBeVisible();
});

test('the tally shows every state of a provider', async ({ app }) => {
  await meter(app).click();
  const rows = (name: string) => block(app, name).getByRole('img');
  const time = String.raw`(\w{3} )?\d\d:\d\d`;

  await expect(rows(SHARED)).toHaveCount(3);
  await expect(rows(SHARED).nth(0)).toHaveAccessibleName(
    new RegExp(`^Session: 37 % used, resets ${time}$`),
  );
  await expect(rows(SHARED).nth(1)).toHaveAccessibleName(
    /^Week: 62 % used, resets \w{3} \d\d:\d\d$/,
  );
  await expect(rows(SHARED).nth(0).locator('[data-on]')).toHaveCount(7);
  await expect(rows(SHARED).nth(2)).toHaveAttribute('data-low');

  await expect(rows('Codex, Work').nth(0)).toHaveAttribute('data-out');
  await expect(rows('Codex, Work').nth(0).locator('[data-on]')).toHaveCount(20);
  await expect(rows('Codex, Home').nth(0)).toHaveAccessibleName('Session: 0 % used');
  // Far away: the date.
  await expect(rows('Codex, Home').nth(1)).toHaveAccessibleName(
    /^Month: 48 % used, resets \d{1,2} \w{3}$/,
  );

  await expect(block(app, 'Gemini')).toContainText(/read at \d\d:\d\d/);
  await expect(rows('Gemini')).toHaveCount(1);
  await expect(block(app, 'Mistral')).toContainText(new RegExp(`Limited until ${time}`));
  await expect(block(app, 'OpenCode Go')).toContainText('No reading');
  await expect(block(app, 'Kimi')).toContainText('Reading…');
});

const INK = 'rgb(15, 15, 15)';
const INK2 = 'rgb(90, 90, 90)';
const INK4 = 'rgb(189, 189, 189)';
const AMBER = 'rgb(168, 100, 0)';
const RED = 'rgb(196, 58, 31)';

test('what is used is coloured by how much is left, and an old reading is not', async ({ app }) => {
  // Of the bars of the meter: Claude, Claude of Vesta, Work, Home and Gemini, which is old.
  const fills = await meter(app)
    .locator('[data-used]')
    .evaluateAll((all) => all.map((bar) => getComputedStyle(bar).fill));
  expect(fills).toEqual([AMBER, RED, RED, INK2, INK4]);

  await meter(app).click();
  const drawn = (name: string, row: number) => {
    const limit = block(app, name).getByRole('img').nth(row);
    return { stroke: limit.locator('[data-on]').first(), percent: limit.locator('output') };
  };
  for (const [name, row, colour] of [
    [SHARED, 0, INK],
    [SHARED, 1, AMBER],
    [SHARED, 2, RED],
    [OWN, 0, RED],
    [OWN, 1, INK],
  ] as const) {
    const { stroke, percent } = drawn(name, row);
    await expect(stroke).toHaveCSS('fill', colour);
    await expect(percent).toHaveCSS('color', colour);
  }
  await expect(drawn('Gemini', 0).stroke).toHaveCSS('fill', INK4);
  await expect(drawn('Gemini', 0).percent).toHaveCSS('color', INK);
});

test('bots are shown by their faces, and a press on them names them', async ({ app }) => {
  await meter(app).click();
  const faces = (name: string) => block(app, name).getByRole('button');
  const pictures = (name: string) => faces(name).locator('.face');

  // From seven bots on, five faces and a number.
  await expect(faces(SHARED)).toHaveAccessibleName(SHARERS);
  await expect(faces(SHARED)).toHaveAttribute('title', SHARERS);
  await expect(pictures(SHARED)).toHaveCount(5);
  await expect(faces(SHARED)).toHaveText('+2');
  await expect(pictures(OWN)).toHaveCount(1);
  await expect(faces(OWN)).toHaveText('');
  // An account with a label of its own stays text.
  await expect(faces('Codex, Work')).toHaveCount(0);
  await expect(block(app, 'Codex, Work').getByRole('heading')).toHaveText('CodexWork');

  // 18 px, each 5 px over the one before. The panel may still be sliding in, so boxes that are
  // compared are read at one moment: between two reads it moves.
  const [first, second] = await pictures(SHARED).evaluateAll((all) =>
    all.map((face) => face.getBoundingClientRect().toJSON() as DOMRect),
  );
  expect([first!.width, first!.height, second!.x - first!.x]).toEqual([18, 18, 13]);

  const names = block(app, SHARED).getByText(SHARERS, { exact: true });
  await expect(names).toHaveCount(0);
  await faces(SHARED).click();
  await expect(names).toBeVisible();
  await expect(faces(SHARED)).toHaveAttribute('aria-expanded', 'true');
  const under = await block(app, SHARED).evaluate((section) => {
    const edge = (at: string) => section.querySelector(at)!.getBoundingClientRect();
    return edge('.q-names').top - edge('h3').bottom;
  });
  expect(under).toBeGreaterThanOrEqual(0);
  await expectOnTop(app);
  await faces(SHARED).click();
  await expect(names).toHaveCount(0);
});

/** As long as real gateways give them. */
const CHATGPT = 'ChatGPT or Codex Subscription';
const LABEL = 'sam.rivera.and.the.night.shift@example.com';

/** The fixture's logins under long names, each with a note. */
function longNames(own: QuotaBlock[]): QuotaBlock[] {
  const [shared, vesta, work] = own;
  const old = { type: 'old', readMs: Date.now() - 3_600_000 } as const;
  const limited = { note: 'Limited', noteUntilMs: Date.now() + 3_600_000 };
  return [
    { ...shared, id: 'code', name: 'Claude Code (subscription)', state: old },
    { ...shared, id: 'chatgpt', name: CHATGPT, state: old },
    { ...vesta, id: 'one', name: CHATGPT, ...limited },
    { ...work, id: 'label', name: CHATGPT, account: LABEL, state: old },
    // A name and a note that have room beside each other.
    { ...work, id: 'short', name: 'Codex', account: 'Work', state: old },
  ];
}

test('a heading that does not fit goes to a second line, with the note at the right', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await withQuota(page, core, longNames);
  await open(page, site, core);
  await meter(page).click();
  await expect(panel(page).locator('.q h3')).toHaveCount(5);
  // Nothing scrolls sideways.
  const [content, room] = await panel(page).evaluate((n) => [n.scrollWidth, n.clientWidth]);
  expect(content).toBeLessThanOrEqual(room);

  const headings = await panel(page)
    .locator('.q h3')
    .evaluateAll((all) =>
      all.map((heading) => {
        const h = heading.getBoundingClientRect();
        const parts = [...heading.children].map((part) => {
          const r = part.getBoundingClientRect();
          return {
            tag: part.tagName,
            left: r.left - h.left,
            right: h.right - r.right,
            middle: r.top + r.height / 2 - h.top,
            cut: part.scrollWidth > part.clientWidth,
          };
        });
        return { height: h.height, parts };
      }),
    );
  for (const { parts } of headings) {
    for (const part of parts) {
      expect(part.left).toBeGreaterThanOrEqual(12);
      expect(part.right).toBeGreaterThanOrEqual(12 - 0.5);
      expect(part.cut).toBe(false);
    }
    // The note is at the right, on whatever line it is.
    expect(parts.at(-1)!.tag).toBe('SMALL');
    expect(parts.at(-1)!.right).toBeCloseTo(12, 0);
  }
  const [code, chatgpt, one, label, short] = headings;
  for (const { height, parts } of [code, chatgpt]) {
    // The faces stay beside the name, and the note is under them.
    const [name, faces, note] = parts;
    expect(Math.abs(faces.middle - name.middle)).toBeLessThan(4);
    expect(note.middle).toBeGreaterThan(22);
    expect(height).toBeGreaterThan(22);
  }
  expect(one.parts.at(-1)!.middle).toBeGreaterThan(22);
  expect(label.parts[1].middle).toBeGreaterThan(label.parts[0].middle + 10);
  // One line, as before.
  expect(short.height).toBe(22);
});

test('the keys reach the faces', async ({ app }) => {
  await meter(app).focus();
  await app.keyboard.press('Enter');
  await expect(panel(app)).toBeFocused();
  await app.keyboard.press('Tab');
  const faces = block(app, SHARED).getByRole('button');
  await expect(faces).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(faces).toHaveAttribute('aria-expanded', 'true');
  await expect(panel(app)).toBeVisible();
  await app.keyboard.press('Space');
  await expect(faces).toHaveAttribute('aria-expanded', 'false');
});

test('the tally opens beside the list of bots, and at the left of a sidebar at the right', async ({
  app,
}) => {
  await asList(app);
  await expect.poll(async () => (await box(bots(app))).width).toBe(272);
  await meter(app).click();
  await expectOnTop(app);
  expect((await box(panel(app))).x).toBe(272 + 12);
  await app.keyboard.press('Control+b');
  await expect(panel(app)).toHaveCount(0);
  await expect.poll(async () => (await box(bots(app))).width).toBe(80);

  await app.keyboard.press('Control+k');
  await app.keyboard.type('Move the sidebar to the right');
  await app.keyboard.press('Enter');
  await expect.poll(async () => (await box(bots(app))).x).toBe(1440 - 80);
  await meter(app).hover();
  await expectOnTop(app);
  const { x, width } = await box(panel(app));
  expect(x + width).toBe(1440 - 80 - 12);
});

test('the finder opens the tally, in the rail and in the list', async ({ app }) => {
  await fromFinder(app);
  await expectOnTop(app);
  await app.keyboard.press('Escape');
  await expect(panel(app)).toHaveCount(0);
  await asList(app);
  await fromFinder(app);
  await expect(block(app, SHARED)).toBeVisible();
});

test('without a provider there is no meter, and the finder says that there is no reading', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await withQuota(page, core, () => []);
  await open(page, site, core);
  await expect(meter(page)).toHaveCount(0);
  await fromFinder(page);
  await expect(panel(page)).toContainText('No reading yet.');
  await page.keyboard.press('Escape');
  await expect(panel(page)).toHaveCount(0);
});

test('a tall tally scrolls under its heading', async ({ page, site, core, problems }) => {
  void problems;
  await page.setViewportSize({ width: 900, height: 600 });
  await withQuota(page, core, () => Array.from({ length: 14 }, (_, i) => live(`Provider ${i + 1}`, 50)));
  await open(page, site, core);
  await meter(page).click();
  await expectOnTop(page);
  const { y, height } = await box(panel(page));
  expect([y, y + height]).toEqual([8, 592]);

  const heading = panel(page).getByText('resets', { exact: true });
  const before = await box(heading);
  await block(page, 'Provider 14').scrollIntoViewIfNeeded();
  await expect(block(page, 'Provider 1')).not.toBeInViewport();
  await expect(block(page, 'Provider 14')).toBeInViewport({ ratio: 1 });
  expect(await box(heading)).toEqual(before);
});

/** The meter and the mark are whole in the window, and nothing is over them. */
async function expectFoot(page: Page) {
  const mark = bots(page).getByRole('button', { name: 'Ortzi' });
  for (const at of [meter(page), mark]) {
    await expect(at).toBeInViewport({ ratio: 1 });
    await at.click({ trial: true });
  }
}

test('the foot stays in sight over a long list, also with the line of an update', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await page.setViewportSize({ width: 900, height: 600 });
  const offer = { version: '0.4.0', releases: [] };
  await installTauri(page, {
    bridge: core,
    token: 'any',
    keychain: true,
    release: { version: '0.2.0', offer },
  });
  await page.goto(site);
  await page.getByRole('button', { name: 'Try the demo', exact: true }).click();
  await expect(botRow(page, 'Orbit')).toBeVisible();
  await expect(bots(page).getByRole('button', { name: /^Update available/ })).toBeInViewport();
  const scrolls = () => bots(page).evaluate((node) => node.scrollHeight > node.clientHeight + 40);
  await expectFoot(page);
  expect(await scrolls()).toBe(true);
  await asList(page);
  await expect.poll(async () => (await box(bots(page))).width).toBe(272);
  await expectFoot(page);
  expect(await scrolls()).toBe(true);
});

test('the times stay right while the tally is open', async ({ page, site, core, problems }) => {
  void problems;
  const at = new Date(2027, 0, 5, 23, 50).getTime();
  await page.clock.install({ time: at });
  const early = new Date(2027, 0, 6, 1, 30).getTime();
  const one = live('Aster', 50);
  one.limits[0]!.resetsMs = early;
  await withQuota(page, core, () => [one]);
  await open(page, site, core);
  await meter(page).click();
  await expect(block(page, 'Aster').getByRole('img')).toHaveAccessibleName(/resets Wed 01:30$/);
  await page.clock.runFor(15 * 60_000);
  await expect(block(page, 'Aster').getByRole('img')).toHaveAccessibleName(/resets 01:30$/);
  await expect(block(page, 'Aster').locator('time')).toHaveText('01:30');
});
