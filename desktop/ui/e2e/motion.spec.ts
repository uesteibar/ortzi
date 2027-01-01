// What comes, goes, opens and closes moves; with reduced motion it is instant, and at the end of the
// chat the view stays at the end. docs/design.md, "Motion".
import type { Page } from '@playwright/test';
import { botRow, expect, refuseLate, test } from './harness';
import { settled, watch } from './moving';

const field = (page: Page) => page.getByRole('main').getByRole('textbox', { name: 'Message' });
const moves = (moved: string[], name: RegExp) => moved.some((one) => name.test(one));

async function openSession(page: Page, id: string) {
  await page.locator(`[data-session="${id}"]`).first().click();
  await expect(page.getByRole('main').locator('.slot').first()).toBeVisible();
}

test('a card that comes grows in, and an answered one sinks as its receipt comes up', async ({ app }) => {
  const seen = await watch(app);
  await field(app).fill('ask edit');
  await field(app).press('Enter');
  const card = app.getByRole('group', { name: 'Approval waiting for you' });
  await expect(card).toBeVisible();
  let { moved, far } = await seen();
  expect(moves(moved, /^row me$/), 'his message').toBe(true);
  expect(moves(moved, /^req$/), 'the card').toBe(true);
  expect(far).toBeLessThan(2);

  const gone = await watch(app, 500);
  await card.getByRole('button', { name: /^Allow once/ }).click();
  await expect(card).toBeHidden();
  ({ moved, far } = await gone());
  expect(moves(moved, /^req leaving$/), 'the card leaves').toBe(true);
  expect(moves(moved, /^row receipt$/), 'the receipt').toBe(true);
  expect(far).toBeLessThan(2);
  // The copy goes with its motion.
  await expect(app.locator('[data-leaving]')).toHaveCount(0);
});

test('a card that waited when the chat opened, and the rows of the chat, stand still', async ({ app }) => {
  const seen = await watch(app, 500);
  await app.getByRole('button', { name: /^Needs you: \d/ }).click();
  await app.getByRole('dialog').getByRole('button', { name: /Orbit wants to run a command/ }).click();
  await expect(app.getByRole('group', { name: 'Approval waiting for you' })).toBeVisible();
  const { moved } = await seen();
  expect(moves(moved, /^req|^row|^steps/)).toBe(false);
});

test('the end of a turn: the status line goes and the Worked line opens, at the end', async ({ app }) => {
  await openSession(app, 's_mer378');
  const chat = app.getByRole('main');
  await expect(chat.locator('.status')).toBeVisible();
  const seen = await watch(app, 500);
  await chat.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(chat.locator('.status')).toHaveCount(0);
  const { moved, far } = await seen();
  expect(moves(moved, /^steps$/), 'the Worked line opens').toBe(true);
  expect(far, 'the view stays at the end').toBeLessThan(2);
  // The send button changed with it, and its old icon went.
  expect(moves(moved, /^swap-i leaving$/)).toBe(true);
});

test('a turn that fails: the Failed line comes as the Worked line does', async ({ app }) => {
  // The demo turn fails some 800 ms after his message.
  const seen = await watch(app, 1500);
  await field(app).fill('fail please');
  await field(app).press('Enter');
  await expect(app.getByRole('main').locator('.failed')).toBeVisible();
  const { moved, far } = await seen();
  expect(moves(moved, /^failed$/), 'the Failed line opens').toBe(true);
  expect(far, 'the view stays at the end').toBeLessThan(2);
});

test('what the provider said folds open and shut under the Failed line, at the end', async ({ app }) => {
  await field(app).fill('fail please');
  await field(app).press('Enter');
  const line = app.getByRole('main').getByRole('button', { name: /^Failed/ });
  await expect(line).toBeVisible();
  await settled(app);
  let seen = await watch(app, 500);
  await line.click();
  let { moved, far } = await seen();
  expect(moves(moved, /^failed-said$/)).toBe(true);
  expect(far).toBeLessThan(2);
  seen = await watch(app, 500);
  await line.click();
  ({ moved } = await seen());
  expect(moves(moved, /^failed-said leaving$/)).toBe(true);
  await expect(app.locator('.failed-said')).toHaveCount(0);
});

test('a Not sent that comes while his message lands opens its room with it', async ({ page, app, core }) => {
  await refuseLate(page, core);
  await app.reload();
  await expect(app.getByRole('main').locator('.slot').first()).toBeVisible();
  // Slowed, so that the refusal comes while the message is still on its way in.
  const devtools = await page.context().newCDPSession(page);
  await devtools.send('Animation.enable');
  await devtools.send('Animation.setPlaybackRate', { playbackRate: 0.05 });
  await field(app).fill('unsent words');
  await field(app).press('Enter');
  const line = app.getByRole('main').locator('.unsent');
  await expect(line).toBeVisible();
  // Where its room is to end holds all of it.
  const short = () =>
    line.evaluate((row) => {
      const fold = row.getAnimations().find((one) => one.id === 'fold');
      const frames = (fold?.effect as KeyframeEffect | undefined)?.getKeyframes();
      return frames ? row.scrollHeight - parseFloat(String(frames.at(-1)!.height)) : 0;
    });
  expect(await short()).toBeLessThan(1);
});

test('a message that did not go, sent again after the chat was left, does not land twice', async ({ app }) => {
  await field(app).fill('unsent words');
  await field(app).press('Enter');
  const again = app.getByRole('main').getByRole('button', { name: 'Send again' });
  await expect(again).toBeVisible();
  await botRow(app, 'Ledger').click();
  await expect(again).toHaveCount(0);
  await botRow(app, 'Orbit').click();
  await expect(again).toBeVisible();
  const seen = await watch(app, 500);
  await again.click();
  await expect(again).toHaveCount(0);
  expect(moves((await seen()).moved, /^row me$|^unsent$/)).toBe(false);
});

test('what opens over the chat closes toward its opener, and a fold closes in place', async ({ app }) => {
  // The model's drop-down.
  await app.getByRole('main').locator('.chip').click();
  await expect(app.getByRole('dialog', { name: 'Model, effort and approvals' })).toBeVisible();
  let seen = await watch(app, 300);
  await app.keyboard.press('Escape');
  expect(moves((await seen()).moved, /^pop leaving$/)).toBe(true);

  // A message from another bot opens and closes in its place: the fixture has one at the top of
  // Orbit's bot chat.
  await botRow(app, 'Orbit').click();
  const peer = app.getByRole('main').getByRole('button', { name: 'Message from Juno' });
  await expect(async () => {
    await app.getByRole('main').locator('.scroll').evaluate((node) => (node.scrollTop = 0));
    await expect(peer).toBeInViewport({ timeout: 200 });
  }).toPass();
  seen = await watch(app, 400);
  await peer.click();
  await expect(app.getByRole('main').locator('.peer-body').first()).toBeVisible();
  expect(moves((await seen()).moved, /^peer-body$/)).toBe(true);
  seen = await watch(app, 400);
  await peer.click();
  expect(moves((await seen()).moved, /^peer-body leaving$/)).toBe(true);
  await expect(app.locator('[data-leaving]')).toHaveCount(0);
});

test.describe('with reduced motion', () => {
  test.use({ contextOptions: { reducedMotion: 'reduce' } });

  test('nothing moves, and nothing is left behind', async ({ app }) => {
    const seen = await watch(app);
    await field(app).fill('ask edit');
    await field(app).press('Enter');
    const card = app.getByRole('group', { name: 'Approval waiting for you' });
    await card.getByRole('button', { name: /^Allow once/ }).click();
    await expect(card).toBeHidden();
    await app.getByRole('main').locator('.chip').click();
    await app.keyboard.press('Escape');
    const { moved } = await seen();
    expect(moved.filter((one) => /req|row|pop|swap|leaving/.test(one))).toEqual([]);
    await expect(app.locator('[data-leaving]')).toHaveCount(0);
  });
});
