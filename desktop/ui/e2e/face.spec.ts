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
