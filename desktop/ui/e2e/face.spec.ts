// The faces of the bots. The core gives a picture, paths or a flat shape, and each is drawn as one
// sealed picture. The fixture has one bot of each of the first two kinds.
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

/** The longer side of what is visible, as a part of the avatar. */
const FIT = 0.95;
/** Corners of a picture without transparency, as a part of its size. */
const CORNER = 0.275;

const picture = (face: Locator) => face.locator('image');

/** The drawing inside a face that comes as paths or as a shape. */
const drawing = async (face: Locator) => {
  const src = (await picture(face).getAttribute('href'))!;
  expect(src).toMatch(/^data:image\/svg\+xml,/);
  return decodeURIComponent(src);
};

const fills = (svg: string) => [...svg.matchAll(/<path [^>]*fill="([^"]+)"/g)].map((m) => m[1]);
const PATHS = ['#f2701d', '#ffffff', '#ffffff'];

/** What is painted of a face, from its middle, in parts of its size. */
async function painted(page: Page, face: Locator) {
  // A face can stand between two pixels, so the picture of the page starts on a whole one.
  const box = (await face.boundingBox())!;
  const clip = { x: Math.floor(box.x), y: Math.floor(box.y), width: 26, height: 26 };
  const png = (await page.screenshot({ clip })).toString('base64');
  const seen = await page.evaluate(async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = document.createElement('canvas');
    const [w, h] = [(canvas.width = image.width), (canvas.height = image.height)];
    const context = canvas.getContext('2d')!;
    context.drawImage(image, 0, 0);
    const pixels = context.getImageData(0, 0, w, h).data;
    const ground = pixels.slice(0, 3);
    let [left, top, right, bottom] = [w, h, 0, 0];
    for (let i = 0; i < w * h; i++) {
      const away = Math.max(...[0, 1, 2].map((c) => Math.abs(pixels[i * 4 + c]! - ground[c]!)));
      if (away < 60) continue;
      const [x, y] = [i % w, Math.floor(i / w)];
      [left, right] = [Math.min(left, x), Math.max(right, x + 1)];
      [top, bottom] = [Math.min(top, y), Math.max(bottom, y + 1)];
    }
    return [left / w, top / h, right / w, bottom / h] as const;
  }, png);
  const [left, top, right, bottom] = seen.map((part) => part * clip.width) as [
    number,
    number,
    number,
    number,
  ];
  return {
    longer: Math.max(right - left, bottom - top) / box.width,
    x: ((left + right) / 2 - (box.x - clip.x)) / box.width,
    y: ((top + bottom) / 2 - (box.y - clip.y)) / box.height,
  };
}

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
  await botRow(app, 'Vesta').click();

  for (const face of [
    botRow(app, 'Vesta').locator('.face'),
    app.getByRole('main').locator('header .face'),
  ]) {
    await expect(picture(face)).toHaveAttribute('href', /^data:image\/png;base64,/);
    const size = (await face.boundingBox())!.width;
    const side = async (name: string) => Number(await picture(face).getAttribute(name));
    expect(await side('width')).toBeCloseTo(size * FIT, 1);
    expect(await side('height')).toBeCloseTo(size * FIT, 1);
    // It has no transparent part, so it gets round corners.
    const corner = Number(await face.locator('mask > rect').first().getAttribute('rx'));
    expect(corner).toBeCloseTo(size * FIT * CORNER, 1);
  }
});

test('a face that comes as paths is those paths and nothing else', async ({ app }) => {
  const inRail = botRow(app, 'Tinker').locator('.face');
  expect(fills(await drawing(inRail))).toEqual(PATHS);

  // And so it is wherever else the bot shows.
  await botRow(app, 'Tinker').click();
  const inHead = app.getByRole('main').locator('header .face');
  await expect.poll(async () => fills(await drawing(inHead))).toEqual(PATHS);
  // Its corners are its own: it is not cut like a picture without transparency.
  await expect(inHead.locator('mask')).toHaveCount(0);

  // A face without paths keeps its shape and its eyes.
  const shape = await drawing(botRow(app, 'Orbit').locator('.face'));
  expect(shape.match(/<ellipse /g)).toHaveLength(2);
});

test.describe('on a fine screen', () => {
  test.use({ deviceScaleFactor: 4 });

  test('a picture, paths and a flat shape stand centred, at one size', async ({ app }) => {
    // The header of a chat has no sign over the picture.
    const face = app.getByRole('main').locator('header .face');
    for (const name of ['Vesta', 'Tinker', 'Juno', 'Civic', 'Ledger']) {
      await botRow(app, name).click();
      await expect(app.getByRole('main').getByRole('heading', { level: 1 })).toHaveText(name);
      await expect(picture(face)).toHaveCount(1);
      // The header slides while the sessions column opens or closes.
      await expect(async () => {
        const seen = await painted(app, face);
        expect(Math.abs(seen.longer - FIT), `${name}: ${JSON.stringify(seen)}`).toBeLessThan(0.03);
        // The header puts it on half a pixel and the browser draws it on a whole one. With what a
        // picture of the screen rounds, that is up to 0.75 px of 24.
        expect(Math.abs(seen.x - 0.5), name).toBeLessThan(0.032);
        expect(Math.abs(seen.y - 0.5), name).toBeLessThan(0.032);
      }).toPass({ timeout: 3000 });
    }
  });
});

test('a picture is measured once, however many places show it', async ({ page, app }) => {
  await page.addInitScript(() => {
    const read = CanvasRenderingContext2D.prototype.getImageData;
    Object.assign(window, { reads: 0 });
    CanvasRenderingContext2D.prototype.getImageData = function (...all) {
      (window as unknown as { reads: number }).reads++;
      return Reflect.apply(read, this, all);
    };
  });
  await app.reload();
  await expect(app.locator('[data-bot] image')).toHaveCount(8);
  await botRow(app, 'Vesta').click();
  await app.keyboard.press('Control+k');
  await expect(app.locator('.f-row image').first()).toBeVisible();
  const different = await app
    .locator('.face image')
    .evaluateAll((all) => new Set(all.map((one) => one.getAttribute('href'))).size);
  expect(await app.evaluate('window.reads')).toBe(different);
});
