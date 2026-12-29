// The faces of the bots. The fixture has one bot whose face comes as paths.
import type { Locator } from '@playwright/test';
import { botRow, expect, test } from './harness';

/** Every mark of a face, in the order it is drawn. */
const marks = (face: Locator) =>
  face
    .locator('*')
    .evaluateAll((all) => all.map((el) => [el.tagName, el.getAttribute('fill') ?? '']));

const PATHS = [
  ['path', '#f2701d'],
  ['path', '#ffffff'],
  ['path', '#ffffff'],
];

/** How a face that is a picture stands on the page. */
const picture = (face: Locator) =>
  face.evaluate((el: HTMLImageElement) => ({
    tag: el.tagName,
    loaded: el.naturalWidth > 0,
    size: [el.clientWidth, el.clientHeight],
    fit: getComputedStyle(el).objectFit,
    at: getComputedStyle(el).objectPosition,
    corners: getComputedStyle(el).borderRadius,
    cut: getComputedStyle(el).maskImage,
  }));

test('a face that comes as a picture is that picture, also when paths come with it', async ({
  app,
  core,
}) => {
  // The fixture's pictured bot has no paths, so they are added on the way to the page.
  await app.routeWebSocket(core, (socket) => {
    socket.connectToServer().onMessage((message) => {
      const sent: unknown = JSON.parse(String(message), (_, value) =>
        value?.image ? { ...value, paths: [{ d: 'M0 0H100V100Z', fill: '#000000' }] } : value,
      );
      socket.send(JSON.stringify(sent));
    });
  });
  await app.reload();

  const inRail = botRow(app, 'Vesta').locator('.face');
  await expect(inRail).toHaveAttribute('src', /^data:image\/png;base64,/);
  // The whole picture in a rounded square: the bot's shape, a triangle, is for its drawn face.
  const shown = {
    tag: 'IMG',
    loaded: true,
    fit: 'cover',
    at: '50% 50%',
    corners: '27.5%',
    cut: 'none',
  };
  await expect.poll(() => picture(inRail)).toEqual({ ...shown, size: [44, 44] });

  await botRow(app, 'Vesta').click();
  const inHead = app.getByRole('main').locator('header .face');
  await expect.poll(() => picture(inHead)).toEqual({ ...shown, size: [24, 24] });});

test('a face that comes as paths is those paths and nothing else', async ({ app }) => {
  const inRail = botRow(app, 'Tinker').locator('.face');
  expect(await marks(inRail)).toEqual(PATHS);
  await expect(inRail).toHaveAttribute('viewBox', '0 0 100 100');
  for (const path of await inRail.locator('path').all())
    await expect(path).toHaveAttribute('d', /^M.+Z$/);

  // And so it is wherever else the bot shows.
  await botRow(app, 'Tinker').click();
  const faces = app.locator('.face').filter({ has: app.locator('path[fill="#f2701d"]') });
  await expect.poll(() => faces.count()).toBeGreaterThan(1);
  for (const face of await faces.all()) expect(await marks(face)).toEqual(PATHS);

  // A face without paths keeps its shape and its eyes.
  await expect(botRow(app, 'Orbit').locator('.face ellipse')).toHaveCount(2);
});
