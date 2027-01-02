// A video and a sound that play in the chat, with real media of the fixture, and a reply with task
// ticks, a callout, formulas and code colour. docs/design.md, "Files and pictures in a message".
import type { Page } from '@playwright/test';
import { botRow, expect, test as base } from './harness';
import { main } from './staged';

type Asked = { id: number; method: string; params: { fileId: string } };

/** What the page asked the bridge about files; with `mediaFails`, getting a file to play fails. */
const test = base.extend<{ asked: Asked[]; mediaFails: boolean }>({
  asked: async ({}, use) => use([]),
  mediaFails: [false, { option: true }],
  page: async ({ page, core, asked, mediaFails }, use) => {
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      socket.onMessage((message) => {
        const call = JSON.parse(String(message)) as Asked;
        if (call.method.endsWith('File')) asked.push(call);
        if (mediaFails && call.method === 'mediaFile')
          socket.send(JSON.stringify({ id: call.id, error: 'The connection broke off' }));
        else server.send(message);
      });
    });
    await use(page);
  },
});

async function openFiled(app: Page) {
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .getByRole('button', { name: /MER-366/ })
    .click();
  await expect(main(app).getByRole('heading', { level: 1 })).toContainText('MER-366');
}

const video = (app: Page) => main(app).locator('.vid');
const sound = (app: Page) => main(app).locator('.snd');
const media = (app: Page, selector: string) =>
  main(app).locator(selector).evaluate((node: HTMLMediaElement) => ({
    time: node.currentTime,
    paused: node.paused,
    length: node.duration,
  }));

test('a video in sight shows its length at once, plays in place, seeks, and one thing plays at a time', async ({
  app,
  asked,
}) => {
  await openFiled(app);
  await video(app).scrollIntoViewIfNeeded();
  // Small and in sight: its first frame and length, before any press.
  await expect(video(app).locator('.len')).toHaveText('0:04');
  expect(asked.map((call) => call.method)).toEqual(['mediaFile']);
  // The sound downloads nothing before a press: it says its size.
  await expect(sound(app).locator('small')).toHaveText(/KB$/);

  await video(app).getByRole('button', { name: 'Play board-run.mp4' }).click();
  await expect(video(app)).toHaveClass(/playing/);
  await expect.poll(async () => (await media(app, '.vid video')).time).toBeGreaterThan(0.3);

  // A press at three quarters of the bar.
  const bar = video(app).getByRole('slider', { name: 'Time' });
  const place = (await bar.boundingBox())!;
  await app.mouse.click(place.x + place.width * 0.75, place.y + place.height / 2);
  await expect.poll(async () => (await media(app, '.vid video')).time).toBeGreaterThan(2.9);
  await bar.focus();
  await app.keyboard.press('ArrowLeft');
  await expect.poll(async () => (await media(app, '.vid video')).time).toBeLessThan(1);

  // The sound plays, and the video stops.
  await sound(app).getByRole('button', { name: 'Play summary.ogg' }).click();
  await expect.poll(async () => (await media(app, '.snd audio')).time).toBeGreaterThan(0.3);
  expect((await media(app, '.vid video')).paused).toBe(true);
  await expect(sound(app).locator('.wave i.on').first()).toBeVisible();
  await expect(sound(app).locator('small')).toHaveText(/^0:0\d$/);

  // The bars seek the sound too.
  const wave = sound(app).locator('.wave');
  const bars = (await wave.boundingBox())!;
  await app.mouse.click(bars.x + bars.width * 0.8, bars.y + bars.height / 2);
  await expect.poll(async () => (await media(app, '.snd audio')).time).toBeGreaterThan(3.8);

  // Ortzi goes to the background: it stops.
  await app.evaluate(() => window.dispatchEvent(new Event('blur')));
  expect((await media(app, '.snd audio')).paused).toBe(true);
});

test.describe('when getting a video fails', () => {
  test.use({ mediaFails: true });

  test('a small video in sight asks by itself once, and after that only a press asks', async ({
    app,
    asked,
  }) => {
    await openFiled(app);
    await video(app).scrollIntoViewIfNeeded();
    await expect.poll(() => asked.length).toBe(1);
    // Time for an asking loop to show itself.
    await app.waitForTimeout(500);
    expect(asked.map((call) => call.method)).toEqual(['mediaFile']);

    await video(app).getByRole('button', { name: 'Play board-run.mp4' }).click();
    await expect.poll(() => asked.length).toBe(2);
    await app.waitForTimeout(500);
    expect(asked).toHaveLength(2);
  });
});

test('a format that does not play here stays a chip, and the hint for another app never shows', async ({
  app,
}) => {
  await openFiled(app);
  const recorded = main(app).locator('.row.bot', { hasText: 'The recording of the new board' });
  await expect(recorded.locator('.bf', { hasText: 'board-run.wmv' })).toBeVisible();
  await expect(recorded).not.toContainText('[[');
  await expect(recorded).not.toContainText('/srv/');
  // The link to the file says its words, and the file stands under the paragraph.
  await expect(recorded.locator('.body').last()).toContainText('is board-run.wmv.');
});

test('a reply shows task ticks, a callout, formulas and code in weight and grey', async ({ app }) => {
  await openFiled(app);
  const rich = main(app).locator('.row.bot', { hasText: 'The retry job has no limit' });
  await expect(rich.locator('.callout > b')).toHaveText('Warning');
  await expect(rich.getByRole('img', { name: 'Done', exact: true })).toHaveCount(1);
  await expect(rich.getByRole('img', { name: 'Not done', exact: true })).toHaveCount(1);
  await expect(rich.locator('.formula math')).toHaveCount(3);
  await expect(rich.locator('div.formula math mfrac')).toHaveCount(2);
  // Money stays text.
  await expect(rich).toContainText('The old plan cost $5 a day and the new one $10.');
  const pre = rich.locator('pre');
  await expect(pre.locator('.k').first()).toHaveText('retry');
  await expect(pre.locator('.c')).toHaveText('# was: none');
  const weights = await pre.locator('.k').first().evaluate((k) => getComputedStyle(k).fontWeight);
  expect(Number(weights)).toBeGreaterThanOrEqual(700);
});
