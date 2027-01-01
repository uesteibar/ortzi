// A picture comes by its id, apart from the rosters and conversations that name it. The test stands
// between the page and the core: it counts the reads, and holds them or refuses them.
import type { Locator, Page } from '@playwright/test';
import { botRow, expect, test as base } from './harness';

const PNG =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
const SKETCH = { name: 'sketch.png', mimeType: 'image/png', buffer: Buffer.from(PNG, 'base64') };
const READ = /^data:image\/(png|jpeg);base64,/;

interface Reads {
  /** The id of every picture that the page asked for. */
  asked: string[];
  /** Answers to reads are held from now on, until `arrive`. */
  hold: boolean;
  arrive(): Promise<void>;
  /** Reads are refused while this is set. */
  refuse: boolean;
  /** What the core says passes through this on its way to the page. */
  alter: (message: string) => string;
}

const test = base.extend<{ reads: Reads }>({
  reads: async ({}, use) => {
    await use({
      asked: [],
      hold: false,
      arrive: async () => {},
      refuse: false,
      alter: (message) => message,
    });
  },
  page: async ({ page, core, reads }, use) => {
    const held: string[] = [];
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      const waiting = new Set<number>();
      reads.arrive = async () => {
        await expect.poll(() => held.length).toBeGreaterThan(0);
        reads.hold = false;
        for (const answer of held.splice(0)) socket.send(answer);
      };
      socket.onMessage((message) => {
        const call = JSON.parse(String(message)) as {
          id: number;
          method: string;
          params: { id?: string };
        };
        if (call.method !== 'picture') return server.send(message);
        const id = call.params.id!;
        reads.asked.push(id);
        if (reads.refuse) {
          socket.send(JSON.stringify({ id: call.id, error: { type: 'notFound', id } }));
          return;
        }
        waiting.add(call.id);
        server.send(message);
      });
      server.onMessage((message) => {
        const answer = JSON.parse(String(message)) as { id?: number };
        if (reads.hold && answer.id !== undefined && waiting.has(answer.id)) {
          held.push(String(message));
        } else socket.send(reads.alter(String(message)));
      });
    });
    await use(page);
  },
});

const main = (app: Page) => app.getByRole('main');
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const mine = (app: Page) => main(app).locator('.row.me', { hasText: 'Which UI stack' });
const layout = (app: Page) => mine(app).getByRole('img', { name: 'layout.png' });
const avatar = (app: Page) => botRow(app, 'Vesta').locator('.face image');

async function openSession(app: Page, name: RegExp) {
  await botRow(app, 'Orbit').click();
  await sessions(app).getByRole('button', { name }).first().click();
  await expect(main(app).getByRole('heading', { level: 1 })).toContainText(name);
}
const openResearch = (app: Page) => openSession(app, /UI stack research/);

/** The chat with the photo that a camera took on its side: 32 by 48 as drawn. */
async function openKeys(app: Page) {
  await botRow(app, 'Juno').click();
  await sessions(app).getByRole('button', { name: /Spare keys/ }).click();
  await expect(main(app).getByRole('heading', { level: 1 })).toContainText('Spare keys');
}
const asks = (app: Page) => main(app).locator('.row.me', { hasText: 'security keys' });
const photo = (app: Page) => asks(app).locator('img.fpic');

const boxes = async (...parts: Locator[]) =>
  Promise.all(parts.map(async (part) => (await part.boundingBox())!));

test('a picture is asked once, wherever it shows and when its chat is opened again', async ({
  app,
  reads,
}) => {
  await botRow(app, 'Vesta').click();
  await expect(main(app).locator('header .face image')).toHaveAttribute('href', READ);
  await app.keyboard.press('Control+k');
  await expect(app.locator('.f-row image').first()).toBeVisible();
  await app.keyboard.press('Escape');

  // The fixture's `layout.png` is the avatar of Vesta: one content, one read.
  await openResearch(app);
  await expect(layout(app)).toHaveAttribute('src', READ);
  await openKeys(app);
  await expect(photo(app)).toHaveAttribute('src', READ);
  await openResearch(app);
  await expect(layout(app)).toHaveAttribute('src', READ);
  await openKeys(app);
  await expect(photo(app)).toHaveAttribute('src', READ);

  expect(reads.asked).toHaveLength(2);
  expect(new Set(reads.asked).size).toBe(2);
});

test('the chat does not move when a slow picture comes', async ({ app, reads }) => {
  reads.hold = true;
  await openKeys(app);
  await expect(photo(app)).toHaveAttribute('src', /^data:image\/svg\+xml,/);
  const parts = [photo(app), asks(app).locator('.bubble'), asks(app)] as const;
  await expect.poll(async () => (await boxes(photo(app)))[0]!.height).toBe(48);
  const before = await boxes(...parts);

  await reads.arrive();
  await expect(photo(app)).toHaveAttribute('src', READ);
  await photo(app).evaluate((img: HTMLImageElement) => img.decode());
  expect(await boxes(...parts)).toEqual(before);
});

test('a read that failed is asked again when the row or the roster comes again', async ({
  app,
  reads,
}) => {
  reads.refuse = true;
  await app.reload();
  await expect.poll(() => reads.asked.length).toBeGreaterThan(0);
  await openKeys(app);
  // Its place is held, with nothing in it. The bot has its drawn face.
  await expect(photo(app)).toHaveAttribute('src', /^data:image\/svg\+xml,/);
  await expect(avatar(app)).toHaveAttribute('href', /^data:image\/svg\+xml,/);

  reads.refuse = false;
  await openResearch(app);
  await openKeys(app);
  await expect(photo(app)).toHaveAttribute('src', READ);

  // A message of his changes what the roster says, and the avatar is asked again with it.
  reads.refuse = true;
  await app.reload();
  await botRow(app, 'Orbit').click();
  await expect(avatar(app)).toHaveAttribute('href', /^data:image\/svg\+xml,/);
  reads.refuse = false;
  const field = main(app).getByRole('textbox', { name: 'Message' });
  await field.fill('and the roster comes again');
  await field.press('Enter');
  await expect(avatar(app)).toHaveAttribute('href', READ);
});

test('a picture that cannot be read leaves the drawn face, not the picture of the bot before', async ({
  app,
  reads,
}) => {
  // Two bots that look alike but for their pictures, and the picture of the second is not there.
  reads.alter = (message) =>
    JSON.stringify(
      JSON.parse(message, (_, at) => {
        const name = at?.name ?? at?.botName;
        if (!at?.face || (name !== 'Vesta' && name !== 'Juno')) return at;
        const image = name === 'Vesta' ? at.face.image : 'not-there';
        return { ...at, face: { shape: 'circle', color: '#888888', paths: [], image } };
      }),
    );
  await app.reload();
  const header = main(app).locator('header .face image');
  await botRow(app, 'Vesta').click();
  await expect(header).toHaveAttribute('href', READ);

  await botRow(app, 'Juno').click();
  await expect(main(app).locator('header')).toContainText('Juno');
  await expect(header).toHaveAttribute('href', /^data:image\/svg\+xml,/);
});

test('what he sends does not blink when it becomes his message', async ({ app, reads }) => {
  await openSession(app, /MER-366/);
  await app.evaluate(() => {
    const seen: string[] = [];
    Object.assign(window, { seen });
    const look = () => {
      for (const img of document.querySelectorAll('img.fpic[alt="sketch.png"]')) {
        seen.push(`${img.closest('.sent') ? 'sending' : 'sent'} ${img.getAttribute('src')}`);
      }
    };
    new MutationObserver(look).observe(document.body, {
      subtree: true,
      childList: true,
      attributes: true,
    });
  });
  // The core's own copy is not read yet when the message comes.
  reads.hold = true;
  const chooser = app.waitForEvent('filechooser');
  await main(app).getByRole('button', { name: 'Attach a file' }).click();
  await (await chooser).setFiles([SKETCH]);
  await main(app).getByRole('button', { name: 'Send', exact: true }).click();

  await expect(main(app).locator('.row.me.sent')).toHaveCount(0);
  const picture = main(app).locator('.row.me').last().getByRole('img', { name: 'sketch.png' });
  await expect(picture).toHaveAttribute('src', READ);
  await reads.arrive();
  await expect(picture).toHaveAttribute('src', READ);

  const seen = await app.evaluate(() => (window as unknown as { seen: string[] }).seen);
  expect(new Set(seen)).toEqual(
    new Set([`sent data:image/png;base64,${PNG}`, `sending data:image/png;base64,${PNG}`]),
  );
});
