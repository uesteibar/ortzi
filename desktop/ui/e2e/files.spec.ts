// Attached files, from the paperclip, a drop or a paste to the message. The test stands between the
// page and the core to read what is sent and to refuse it.
import type { Page } from '@playwright/test';
import type { Attachment } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

const PNG =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
const NOTES = 'notes';
const REASON = 'Answer the question first: an answer takes no files';

const picture = { name: 'sketch.png', mimeType: 'image/png', buffer: Buffer.from(PNG, 'base64') };
const notes = { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from(NOTES) };
const attachedPicture: Attachment = {
  name: picture.name,
  mimeType: picture.mimeType,
  dataBase64: PNG,
};
const attachedNotes: Attachment = {
  name: notes.name,
  mimeType: notes.mimeType,
  dataBase64: btoa(NOTES),
};

interface Wire {
  /** Every message with files that the page sent. */
  sent: { method: string; text: string; attachments: Attachment[] }[];
  /** Messages with files are held from now on, until `refuse` or `release` answers them. */
  hold: boolean;
  refuse(): Promise<void>;
  release(): Promise<void>;
  /** Every conversation that the core shows is at this level of effort. */
  effort?: string;
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({}, use) => {
    await use({ sent: [], hold: false, refuse: async () => {}, release: async () => {} });
  },
  page: async ({ page, core, wire }, use) => {
    const held: { refuse(): void; release(): void }[] = [];
    const answer = async (how: 'refuse' | 'release') => {
      await expect.poll(() => held.length).toBeGreaterThan(0);
      wire.hold = false;
      held.splice(0).forEach((call) => call[how]());
    };
    wire.refuse = () => answer('refuse');
    wire.release = () => answer('release');
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      server.onMessage((message) => {
        const text = String(message);
        const level = wire.effort && `"effort":"${wire.effort}"`;
        socket.send(level ? text.replace(/"effort":"\w+"/g, level) : text);
      });
      socket.onMessage((message) => {
        const call = JSON.parse(String(message)) as {
          id: number;
          method: string;
          params: { text?: string; attachments?: Attachment[] };
        };
        const { text, attachments } = call.params;
        if (!attachments) return server.send(message);
        wire.sent.push({ method: call.method, text: text!, attachments });
        if (!wire.hold) return server.send(message);
        const error = { type: 'refused', reason: REASON };
        held.push({
          refuse: () => socket.send(JSON.stringify({ id: call.id, error })),
          release: () => server.send(message),
        });
      });
    });
    await use(page);
  },
});

const main = (app: Page) => app.getByRole('main');
const field = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const files = (app: Page) => main(app).getByRole('list', { name: 'Attached files' });
const items = (app: Page) => files(app).getByRole('listitem');
const clip = (app: Page) => main(app).getByRole('button', { name: 'Attach a file' });
const send = (app: Page) => main(app).getByRole('button', { name: 'Send', exact: true });
const mic = (app: Page) => main(app).getByRole('button', { name: 'Record a voice note' });
const remove = (app: Page, name: string) =>
  main(app).getByRole('button', { name: `Remove ${name}` });
const title = (app: Page) => main(app).getByRole('heading', { level: 1 });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const mine = (app: Page) => main(app).locator('.row.me').last();
const dropLine = (app: Page) => app.getByText('Drop to attach');

async function openSession(app: Page, name: RegExp) {
  await botRow(app, 'Orbit').click();
  await sessions(app).getByRole('button', { name }).click();
  await expect(title(app)).toContainText(name);
}
const openIdle = (app: Page) => openSession(app, /MER-366/);

async function pick(app: Page, chosen: (typeof notes)[]) {
  const chooser = app.waitForEvent('filechooser');
  await clip(app).click();
  await (await chooser).setFiles(chosen);
  // Send, under whatever name, waits until the files are read.
  await expect(main(app).locator('button.send')).toBeEnabled();
}

/** What a drag from outside, or the clipboard, holds. */
function transfer(app: Page, held: { name: string; type: string; text: string }[], words = '') {
  return app.evaluateHandle(
    ([held, words]) => {
      const data = new DataTransfer();
      for (const { name, type, text } of held) data.items.add(new File([text], name, { type }));
      if (words) data.setData('text/plain', words);
      return data;
    },
    [held, words] as const,
  );
}
const dropped = { name: 'plan.md', type: 'text/markdown', text: '# Plan' };

/** Gives false when the page took the paste for itself. */
async function paste(app: Page, data: Awaited<ReturnType<typeof transfer>>) {
  return field(app).evaluate(
    (node, clipboardData) =>
      node.dispatchEvent(
        new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }),
      ),
    data,
  );
}

test('the paperclip picks several files, shown above the text', async ({ app }) => {
  await openIdle(app);
  await expect(mic(app)).toBeVisible();
  await expect(send(app)).toBeDisabled();
  await pick(app, [picture, notes]);

  await expect(items(app)).toHaveCount(2);
  await expect(files(app).getByRole('img', { name: 'sketch.png' })).toBeVisible();
  await expect(items(app).nth(1)).toContainText('notes.txt');
  await expect(items(app).nth(1)).toContainText('5 B');
  await expect(field(app)).toBeFocused();
  await expect(send(app)).toBeEnabled();
  // Voice and files do not go in one message.
  await expect(mic(app)).toHaveCount(0);
  const above = (await files(app).boundingBox())!;
  expect(above.y + above.height).toBeLessThanOrEqual((await field(app).boundingBox())!.y);
});

test('a file is removed by its control, and by Backspace in an empty field', async ({ app }) => {
  await openIdle(app);
  await pick(app, [picture, notes, { ...notes, name: 'third.txt' }]);
  await remove(app, 'notes.txt').click();
  await expect(items(app)).toHaveCount(2);
  await expect(field(app)).toBeFocused();

  await field(app).fill('ab');
  await field(app).press('Backspace');
  await expect(items(app)).toHaveCount(2);
  await field(app).press('Backspace');
  await expect(field(app)).toHaveValue('');
  await expect(items(app)).toHaveCount(2);
  await field(app).press('Backspace');
  await expect(items(app)).toHaveCount(1);
  await expect(files(app).getByRole('img', { name: 'sketch.png' })).toBeVisible();

  await remove(app, 'sketch.png').focus();
  await app.keyboard.press('Enter');
  await expect(files(app)).toHaveCount(0);
  await expect(mic(app)).toBeVisible();
  await expect(send(app)).toBeDisabled();
});

test('the files stay with their conversation', async ({ app }) => {
  await openIdle(app);
  await pick(app, [notes]);
  await botRow(app, 'Civic').click();
  await expect(files(app)).toHaveCount(0);
  await openIdle(app);
  await expect(items(app)).toContainText(['notes.txt']);
});

test('a drop on the chat pane adds the files', async ({ app }) => {
  await openIdle(app);
  const dataTransfer = await transfer(app, [dropped]);
  const inside = title(app);
  await inside.dispatchEvent('dragenter', { dataTransfer });
  await inside.dispatchEvent('dragover', { dataTransfer });
  await expect(dropLine(app)).toBeVisible();
  await inside.dispatchEvent('drop', { dataTransfer });

  await expect(dropLine(app)).toHaveCount(0);
  await expect(items(app)).toContainText(['plan.md']);
  await expect(field(app)).toBeFocused();

  // Beside the pane a drop is refused, so that the window does not open the file.
  const kept = await sessions(app).evaluate((node, dataTransfer) => {
    const event = new DragEvent('drop', { dataTransfer, bubbles: true, cancelable: true });
    return !node.dispatchEvent(event);
  }, dataTransfer);
  expect(kept).toBe(true);
  await expect(items(app)).toHaveCount(1);
});

test('the line goes when the drag leaves the pane', async ({ app }) => {
  await openIdle(app);
  const dataTransfer = await transfer(app, [dropped]);
  await main(app).dispatchEvent('dragenter', { dataTransfer });
  await expect(dropLine(app)).toBeVisible();
  await main(app).dispatchEvent('dragleave', { dataTransfer });
  await expect(dropLine(app)).toHaveCount(0);
});

test('a paste adds the files or the picture, and pasted text stays text', async ({
  app,
  context,
}) => {
  await openIdle(app);
  const screenshot = { name: 'image.png', type: 'image/png', text: 'pixels' };
  expect(await paste(app, await transfer(app, [screenshot]))).toBe(false);
  await expect(files(app).getByRole('img', { name: /^Pasted image \d\d\.\d\d\.\d\d\.png$/ }))
    .toBeVisible();
  expect(await paste(app, await transfer(app, [dropped]))).toBe(false);
  await expect(items(app)).toHaveCount(2);
  await expect(items(app).nth(1)).toContainText('plan.md');

  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await app.evaluate(() => navigator.clipboard.writeText('a line of text'));
  await field(app).press('Control+v');
  await expect(field(app)).toHaveValue('a line of text');
  await expect(items(app)).toHaveCount(2);
});

test('files with no text are sent, and stand above the text of the message', async ({
  app,
  wire,
}) => {
  await openIdle(app);
  await pick(app, [picture, notes]);
  await field(app).press('Enter');

  await expect(files(app)).toHaveCount(0);
  await expect(mine(app).getByRole('img', { name: 'sketch.png' })).toBeVisible();
  await expect(mine(app)).toContainText('notes.txt');
  await expect(mine(app).locator('.bubble')).toHaveCount(0);
  expect(wire.sent).toEqual([
    { method: 'send', text: '', attachments: [attachedPicture, attachedNotes] },
  ]);
});

test('a message with files waits on its row while the core takes it', async ({ app, wire }) => {
  await openIdle(app);
  wire.hold = true;
  await pick(app, [picture, notes]);
  await field(app).fill('See these.');
  await field(app).press('Enter');

  await expect(field(app)).toHaveValue('');
  await expect(field(app)).toBeFocused();
  await expect(files(app)).toHaveCount(0);
  const row = main(app).locator('.row.me.sent');
  const opacity = () =>
    row.locator('.fchip').evaluate((node) => getComputedStyle(node).opacity);
  await expect(row).toContainText('See these.');
  expect(Number(await opacity())).toBeLessThan(1);

  await wire.release();
  await expect(row).toHaveCount(0);
  await expect(mine(app)).toContainText('See these.');
  await expect(mine(app)).toContainText('notes.txt');
  await expect(main(app).locator('.row.me', { hasText: 'See these.' })).toHaveCount(1);
});

test('a refused message keeps its files and its reason', async ({ app, wire }) => {
  await openIdle(app);
  wire.hold = true;
  await pick(app, [notes]);
  await field(app).press('Enter');
  await wire.refuse();

  const row = main(app).locator('.row.me.sent');
  await expect(row).toContainText(REASON);
  await expect(row).toContainText('notes.txt');
  await row.getByRole('button', { name: 'Try again' }).click();
  await expect(row).toHaveCount(0);
  await expect(mine(app)).toContainText('notes.txt');
  expect(wire.sent[1]).toEqual(wire.sent[0]);

  wire.hold = true;
  await pick(app, [{ ...notes, name: 'other.txt' }]);
  await field(app).press('Enter');
  await wire.refuse();
  await row.getByRole('button', { name: 'Discard', exact: true }).click();
  await expect(row).toHaveCount(0);
  await expect(main(app)).not.toContainText('other.txt');
});

test('during a turn files are queued, not steered', async ({ app, wire }) => {
  await openSession(app, /MER-378/);
  await pick(app, [notes]);
  await expect(main(app)).toContainText('Files wait for the turn to end');
  await expect(main(app).getByRole('button', { name: 'Queue', exact: true })).toHaveCount(1);
  await expect(main(app).getByRole('button', { name: 'Steer', exact: true })).toHaveCount(0);
  await field(app).press('Control+Enter');

  await expect(app.getByRole('group', { name: 'Queued messages' })).toContainText('notes.txt');
  await expect(main(app).locator('.row.me.sent')).toHaveCount(0);
  expect(wire.sent.map((call) => call.method)).toEqual(['send']);
});

test('a file over 64 MB is refused with one line', async ({ app }) => {
  await openIdle(app);
  const dataTransfer = await app.evaluateHandle(() => {
    const data = new DataTransfer();
    data.items.add(new File([new Uint8Array(64 * 1024 * 1024 + 1)], 'film.mov'));
    return data;
  });
  await main(app).dispatchEvent('drop', { dataTransfer });

  await expect(main(app).getByRole('status')).toHaveText('film.mov is larger than 64 MB');
  await expect(files(app)).toHaveCount(0);
  await expect(send(app)).toBeDisabled();
  await pick(app, [notes]);
  await expect(main(app)).not.toContainText('larger than');
});

test('a message of his shows its picture and its file', async ({ app }) => {
  await openSession(app, /UI stack research/);
  const message = main(app).locator('.row.me', { hasText: 'Which UI stack' });
  const shown = message.getByRole('img', { name: 'layout.png' });
  await expect.poll(() => shown.evaluate((img: HTMLImageElement) => img.naturalWidth))
    .toBeGreaterThan(0);
  const { width, height, natural } = await shown.evaluate((img: HTMLImageElement) => ({
    width: img.clientWidth,
    height: img.clientHeight,
    natural: img.naturalWidth / img.naturalHeight,
  }));
  expect(width).toBeLessThanOrEqual(320);
  expect(width / height).toBeCloseTo(natural, 1);
  await expect(message).toContainText('requirements.md');
  await expect(message).toContainText('3 KB');
  const above = (await shown.boundingBox())!;
  const words = (await message.locator('.bubble').boundingBox())!;
  expect(above.y + above.height).toBeLessThanOrEqual(words.y);
});

test('a new session takes files in its first message', async ({ app, wire }) => {
  await botRow(app, 'Civic').click();
  await app.getByRole('button', { name: 'New session', exact: true }).click();
  await expect(title(app)).toHaveText('New session');
  await pick(app, [notes]);
  // Esc leaves only an empty draft.
  await app.keyboard.press('Escape');
  await expect(title(app)).toHaveText('New session');

  wire.hold = true;
  await send(app).click();
  await expect(main(app).locator('.row.me.sent')).toContainText('notes.txt');
  await wire.release();
  await expect(title(app)).not.toHaveText('New session');
  await expect(mine(app)).toContainText('notes.txt');
  expect(wire.sent).toEqual([{ method: 'createSession', text: '', attachments: [attachedNotes] }]);
});

test('an effort that the control does not offer shows by its name', async ({ app, wire }) => {
  wire.effort = 'xhigh';
  await openIdle(app);
  const chip = main(app).getByTitle('Model and effort');
  await expect(chip).toContainText('Extra high');
  await chip.click();
  const picker = app.getByRole('dialog', { name: 'Model and effort' });
  await expect(picker).toContainText('Effort · Extra high');
  const levels = picker.getByRole('group', { name: 'Effort' }).getByRole('button');
  await expect(levels).toHaveText(['Low', 'Medium', 'High']);
  await expect(levels.and(picker.locator('[aria-pressed="true"]'))).toHaveCount(0);
});
