// Copy of a whole message: the button beside its time, and ⇧⌘C for the last reply.
import type { Page } from '@playwright/test';
import type { Item } from '../src/core/types';
import { expect, test } from './harness';
import { box, main, reply, scroller, staged } from './staged';

/** With formulas, and a file that is drawn as a card and reads as its name. */
const WRITTEN = 'The rate is $r$.\n\n$$\nr = \\frac{a}{b}\n$$\n\nreport.pdf';

const rich: Item = {
  id: 'rich',
  timeMs: 0,
  body: {
    type: 'reply',
    markdown: WRITTEN,
    streaming: false,
    to: null,
    parts: [{ type: 'markdown', text: 'The rate is drawn.' }],
  },
};
const own = (id: string, text: string, voiceSeconds: number | null = null): Item => ({
  id,
  timeMs: 0,
  body: { type: 'user', text, steer: false, voiceSeconds, files: [], notSent: null },
});
const filesOnly: Item = {
  id: 'files',
  timeMs: 0,
  body: {
    type: 'user',
    text: '',
    steer: false,
    voiceSeconds: null,
    files: [
      { id: 'f', name: 'board.png', mimeType: 'image/png', kind: 'file', sizeBytes: 10, image: null, gone: null, opens: false },
    ],
    notSent: null,
  },
};
const peer: Item = {
  id: 'peer',
  timeMs: 0,
  body: { type: 'peer', from: 'Aster', markdown: 'From the other bot.', parts: [] },
};

const row = (page: Page, words: string) => main(page).locator('.row').filter({ hasText: words });
const button = (page: Page, words: string) =>
  row(page, words).getByRole('button', { name: 'Copy message' });
const checked = (page: Page) => main(page).getByRole('button', { name: 'Copied' });
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText());

test.use({ permissions: ['clipboard-read', 'clipboard-write'] });

test('a reply has its copy before its time, which a hover uncovers', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await staged(page, site, core, [rich]);
  const time = row(page, 'drawn').locator('time');
  await expect(row(page, 'drawn').locator('.at')).toHaveCSS('opacity', '0');

  await row(page, 'drawn').hover();
  await expect(row(page, 'drawn').locator('.at')).toHaveCSS('opacity', '1');
  const [words, copy, at] = [
    await box(row(page, 'drawn').locator('.body')),
    await box(button(page, 'drawn')),
    await box(time),
  ];
  expect(words.x + words.width).toBeLessThanOrEqual(copy.x);
  expect(copy.x + copy.width).toBeLessThanOrEqual(at.x);

  await button(page, 'drawn').click();
  await expect(checked(page)).toBeVisible();
  expect(await clipboard(page)).toBe(WRITTEN);
  // The check stays while the pointer is elsewhere, and goes after a moment.
  await page.mouse.move(0, 0);
  await expect(row(page, 'drawn').locator('.at')).toHaveCSS('opacity', '1');
  await expect(checked(page)).toHaveCount(0, { timeout: 3000 });
  await expect(row(page, 'drawn').locator('.at')).toHaveCSS('opacity', '0');
});

test('his message has its copy between the time and the bubble', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await staged(page, site, core, [own('asked', 'Why so slow?'), own('said', 'Said aloud.', 4)]);
  await row(page, 'Why so slow?').hover();
  const [at, copy, bubble] = [
    await box(row(page, 'Why so slow?').locator('time')),
    await box(button(page, 'Why so slow?')),
    await box(row(page, 'Why so slow?').locator('.bubble')),
  ];
  expect(at.x + at.width).toBeLessThanOrEqual(copy.x);
  expect(copy.x + copy.width).toBeLessThanOrEqual(bubble.x);
  await button(page, 'Why so slow?').click();
  await expect(checked(page)).toBeVisible();
  expect(await clipboard(page)).toBe('Why so slow?');

  // A voice note: what was heard.
  const voice = main(page).locator('.row').last();
  await voice.hover();
  await voice.getByRole('button', { name: 'Copy message' }).click();
  await expect.poll(() => clipboard(page)).toBe('Said aloud.');
});

test('a message of files only and one from another bot have no copy', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await staged(page, site, core, [peer, filesOnly]);
  await main(page).getByRole('button', { name: 'Message from Aster' }).click();
  await expect(main(page).getByText('From the other bot.')).toBeVisible();
  await expect(main(page).getByText('board.png')).toBeVisible();
  await expect(main(page).getByRole('button', { name: 'Copy message' })).toHaveCount(0);
});

test('a one-line message is no higher for its copy, at the smallest text', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await staged(page, site, core, [reply('one', 'One line.'), own('asked', 'Short.')]);
  for (let i = 0; i < 3; i++) await page.keyboard.press('Control+-');
  for (const [words, part] of [
    ['One line.', '.body'],
    ['Short.', '.bubble'],
  ] as const) {
    await expect(button(page, words)).toBeAttached();
    expect((await box(row(page, words))).height).toBeCloseTo(
      (await box(row(page, words).locator(part))).height,
      0,
    );
  }
});

test('the keyboard reaches the copy, which then shows with the time', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await staged(page, site, core, [reply('one', 'One line.')]);
  await page.keyboard.press('Shift');
  await button(page, 'One line.').focus();
  await expect(row(page, 'One line.').locator('.at')).toHaveCSS('opacity', '1');
  await page.keyboard.press('Enter');
  await expect(checked(page)).toBeVisible();
  expect(await clipboard(page)).toBe('One line.');
});

test('a refused copy shows no check', async ({ page, site, core, problems }) => {
  void problems;
  await staged(page, site, core, [reply('one', 'One line.')]);
  await page.evaluate(() => {
    navigator.clipboard.writeText = () => Promise.reject(new DOMException('NotAllowedError'));
  });
  await row(page, 'One line.').hover();
  await button(page, 'One line.').click();
  await page.waitForTimeout(200);
  await expect(checked(page)).toHaveCount(0);
});

const LONG = Array.from({ length: 70 }, (_, i) => `Long line ${i + 1}.`).join('\n\n');

test('on a long reply the copy stays in sight with the time', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await staged(page, site, core, [reply('long', LONG)]);
  // The end of the chat: the top of the reply is far above.
  const view = await box(scroller(page));
  await page.mouse.move(view.x + view.width / 2, view.y + view.height / 2);
  await expect(async () => {
    const copy = await box(button(page, 'Long line 1.'));
    expect(copy.y).toBeGreaterThanOrEqual(view.y);
    expect(copy.y + copy.height).toBeLessThanOrEqual(view.y + view.height);
  }).toPass({ timeout: 2000 });
});

test('⇧⌘C copies the last reply, also from the composer', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await staged(page, site, core, [
    reply('old', 'An older answer.'),
    reply('last', 'The last answer.'),
    own('asked', 'And his own words.'),
  ]);
  const composer = main(page).getByRole('textbox');
  await composer.fill('a draft');
  await page.keyboard.press('Control+Shift+C');
  await expect(row(page, 'The last answer.').getByRole('button', { name: 'Copied' })).toBeVisible();
  expect(await clipboard(page)).toBe('The last answer.');
  await expect(composer).toHaveValue('a draft');
});

test('⇧⌘C copies the last reply when it is scrolled away', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const asked = Array.from({ length: 60 }, (_, i) => own(`q${i}`, `Question ${i}.`));
  await staged(page, site, core, [reply('long', LONG), reply('last', 'The last answer.'), ...asked]);
  await expect(main(page).getByText('Question 59.')).toBeVisible();
  await expect(main(page).getByText('The last answer.')).toHaveCount(0);
  await page.keyboard.press('Control+Shift+C');
  await expect.poll(() => clipboard(page)).toBe('The last answer.');
});

test('the help sheet has the key', async ({ app }) => {
  await app.keyboard.press('Control+/');
  await expect(app.getByRole('dialog').getByText('Copy the last reply')).toBeVisible();
});

test('a widget reply copies the bot’s words and a page card has no copy', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const widgetFile = {
    id: 'w1',
    name: 'runs.html',
    mimeType: 'text/html',
    kind: 'file' as const,
    sizeBytes: 42,
    image: null,
    gone: null,
    opens: false,
  };
  const widgetReply: Item = {
    id: 'wreply',
    timeMs: 0,
    body: {
      type: 'reply',
      markdown: 'The numbers:\n\nruns.html',
      streaming: false,
      to: null,
      parts: [
        { type: 'markdown', text: 'The numbers:' },
        { type: 'widget', file: widgetFile, reads: 0 },
      ],
    },
  };
  const pageCard: Item = {
    id: 'pcard',
    timeMs: 0,
    body: {
      type: 'page',
      page: {
        label: 'Dashboard mockup',
        kind: {
          type: 'html',
          file: { ...widgetFile, id: 'p1', name: 'mockup.html' },
        },
      },
    },
  };
  await staged(page, site, core, [widgetReply, pageCard]);

  // A page card has no copy button, and ⇧⌘C skips it for the last reply.
  await expect(row(page, 'Dashboard mockup').getByRole('button', { name: 'Copy message' })).toHaveCount(0);
  await row(page, 'The numbers:').hover();
  await button(page, 'The numbers:').click();
  await expect(checked(page)).toBeVisible();
  expect(await clipboard(page)).toBe('The numbers:\n\nruns.html');

  await page.evaluate(() => navigator.clipboard.writeText(''));
  await page.keyboard.press('Control+Shift+C');
  await expect.poll(() => clipboard(page)).toBe('The numbers:\n\nruns.html');
});
