// The live proof: the UI, the dev bridge and a rig gateway. `just desktop-rig-e2e` runs it and
// stops the rig also when a step fails. The bridge takes the rig's token from ORTZI_TOKEN.
//
// The tests share one rig and run in the order of this file. Each works in a session of its own
// where it can, and the last one stops the rig.
import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import type { Locator, Page } from '@playwright/test';
import type { Push } from '../src/core/types';
import { botRow, expect, expectCalm, expectSteering, startCore, test as base } from './harness';
import { fillQueue, sendAsAnother } from './other';

const ROOT = fileURLToPath(new URL('../../..', import.meta.url));
/** Longer than a scripted turn with a tool call takes. */
const TURN = { timeout: 30_000 };
/** Longer than the two seconds between the core's listings of the gateway. */
const PAST_A_LISTING_MS = 3000;
/** A folder for pictures of the screens, when a run is to leave some. */
const SHOTS = process.env.ORTZI_SHOTS;

function fromRecipe(name: string) {
  const value = process.env[name];
  if (!value) throw new Error('Run this with: just desktop-rig-e2e');
  return value;
}

/** The ids of the rig's bots. What the UI calls each of them is the core's to say. */
const RIG_BOTS = ['alpha', 'beta', 'default'] as const;
type Names = Record<(typeof RIG_BOTS)[number], string>;
/** The names that the roster of the running test gave them. */
let named: Names;

/** The names in the first roster of the bridge that has all of the rig's bots. */
function botNames(bridge: string) {
  return new Promise<Names>((done, fail) => {
    const socket = new WebSocket(bridge);
    socket.onerror = () => fail(new Error('The bridge gave no roster'));
    socket.onmessage = ({ data }) => {
      const push = JSON.parse(String(data)) as Push;
      if (push.event !== 'roster') return;
      const names = new Map(push.payload.bots.map((bot) => [bot.id, bot.name]));
      if (!RIG_BOTS.every((id) => names.has(id))) return;
      socket.close();
      done(Object.fromEntries(RIG_BOTS.map((id) => [id, names.get(id)!])) as Names);
    };
  });
}

/** The page on a core of its own on the rig, with the bot `alpha` open. */
const test = base.extend<{ live: Page }>({
  live: async ({ page, site, problems }, use) => {
    void problems;
    const core = await startCore(['--gateway', fromRecipe('ORTZI_GATEWAY')]);
    try {
      named = await botNames(core.address);
      await page.goto(`${site}/?bridge=${encodeURIComponent(core.address)}`);
      for (const id of RIG_BOTS) await expect(botRow(page, named[id])).toBeVisible();
      await botRow(page, named.alpha).click();
      await expect(project(page, 'Atlas')).toBeVisible();
      await use(page);
    } finally {
      await core.stop();
    }
  },
});

test.describe.configure({ timeout: 120_000 });

const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const statusLine = (page: Page) => page.locator('.status');
const sessions = (page: Page) => page.getByRole('complementary', { name: 'Sessions' });
const project = (page: Page, name: string) => sessions(page).getByRole('region', { name });
/** The row of the conversation on screen. */
const openRow = (within: Locator) => within.locator('.srow[aria-current="page"]');
const said = (page: Page, text: string) => main(page).getByText(text, { exact: true });
const CONTROLS = 'Model, effort and approvals';
const chip = (page: Page) => main(page).getByTitle(CONTROLS, { exact: true });
const chipModel = (page: Page) => chip(page).locator('.mdl');
const chipEffort = (page: Page) => chip(page).locator('.lvl');
const dropDown = (page: Page) => page.getByRole('dialog', { name: CONTROLS, exact: true });
const stopButton = (page: Page) => main(page).getByRole('button', { name: 'Stop', exact: true });
const needsButton = (page: Page) => page.getByRole('button', { name: /^Needs you:/ });
/** A gateway may take a while to end a turn that has said its last word. */
const turnOver = (page: Page) => expect(statusLine(page)).toBeHidden(TURN);

async function picture(page: Page, name: string) {
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png`, animations: 'disabled' });
}

/** Types into the composer and presses Enter, or another key. */
async function type(page: Page, text: string, key = 'Enter') {
  await field(page).click();
  await field(page).fill(text);
  await field(page).press(key);
}

/** A new session of a project, from the "+" of its header, with one short turn that has ended. */
async function newSession(page: Page, name: string, first: string) {
  await project(page, name).locator('.gh').hover();
  await project(page, name)
    .getByRole('button', { name: `New session in ${named.alpha} › ${name}` })
    .click();
  await expect(main(page).getByRole('heading', { name: 'New session' })).toBeVisible();
  await type(page, `[[say ${first}]]`);
  await expect(said(page, first)).toBeVisible(TURN);
  await turnOver(page);
  await expect(openRow(project(page, name))).toBeVisible();
}

/** Keeps every text the status line shows: a short turn's line is gone before a poll sees it. */
async function recordStatus(page: Page) {
  await page.evaluate(() => {
    const seen = ((window as { statuses?: string[] }).statuses = [] as string[]);
    new MutationObserver(() => {
      const text = document.querySelector('.status .step-w')?.textContent;
      if (text && seen.at(-1) !== text) seen.push(text);
    }).observe(document.body, { childList: true, subtree: true, characterData: true });
  });
  return () => page.evaluate(() => (window as { statuses?: string[] }).statuses ?? []);
}

test('the UI reads a rig gateway and talks to it', async ({ live: page }) => {
  await expect(page.getByRole('status', { name: 'Connection' })).toBeHidden();
  const atlas = project(page, 'Atlas');
  await expect(atlas.locator('.gcount')).toHaveText('2');
  await expect(project(page, 'Borealis').locator('.gcount')).toHaveText('1');

  await atlas.getByRole('button', { name: /Plan the atlas index/ }).click();
  await expect(main(page).getByText('[[say Noted: Plan the atlas index]]')).toBeVisible();
  await expect(said(page, 'Noted: Plan the atlas index')).toBeVisible();

  const statuses = await recordStatus(page);
  await type(page, '[[say Hello from the rig.]]');
  await expect(main(page).getByText('[[say Hello from the rig.]]')).toBeVisible();
  await expect(said(page, 'Hello from the rig.')).toBeVisible(TURN);
  await turnOver(page);
  expect(await statuses()).not.toEqual([]);

  // A steer during a tool call shows at once, and the turn ends with the reply below it. The bot
  // does not wait for the command, which would run for a minute.
  await type(page, '[[tool 60 | Running the tool first.]] [[say Done with the tool.]]');
  await expect(statusLine(page)).toContainText('sleep 60 && echo rig-tool-finished', TURN);
  await statusLine(page).click();
  await expect(statusLine(page)).toContainText('Running a command');
  await expect(main(page).locator('.step')).toHaveText([/^sleep 60 && echo rig-tool-finished/]);
  await type(page, 'Name the file atlas.md.');
  const steer = main(page).locator('.row.me.steer').filter({ hasText: 'Name the file atlas.md.' });
  await expect(steer).toBeVisible();
  await expect(field(page)).toHaveValue('');
  const reply = said(page, 'Done with the tool.');
  await expect(reply).toBeVisible(TURN);
  await turnOver(page);
  // A reply comes in at a pace of its own, and its HTML is written again until its soft edge has
  // gone: the box of a paragraph that is replaced meanwhile is null.
  await expect(main(page).locator('.body span[style]')).toHaveCount(0);
  expect((await steer.boundingBox())!.y).toBeLessThan((await reply.boundingBox())!.y);

  // The steps that he opened are still there, over one small line.
  const worked = main(page).locator('.steps-h');
  await expect(worked).toHaveText(/^Worked( for \d+s)? · 1 step$/);
  await expect(worked).toHaveAttribute('aria-expanded', 'true');
  await expect(main(page).locator('.step')).toHaveCount(1);

  // Stop ends a running turn, long before its reply is through.
  await type(page, '[[stream 60 0.5]]');
  await expect(main(page).getByText(/part1 part2/)).toBeVisible(TURN);
  await stopButton(page).click();
  await expect(stopButton(page)).toBeHidden();
  await expect(statusLine(page)).toBeHidden();
  await expect(main(page).getByText(/part60/)).toHaveCount(0);
});

test('a new session starts in the project that it was asked for', async ({ live: page }) => {
  const atlas = project(page, 'Atlas');
  const before = Number(await atlas.locator('.gcount').innerText());
  await newSession(page, 'Atlas', 'Made from the header.');
  await expect(atlas.locator('.gcount')).toHaveText(String(before + 1));
  await expect(atlas.locator('.srow').first()).toHaveAttribute('aria-current', 'page');

  // The shortcut takes the place of what is on screen.
  const borealis = project(page, 'Borealis');
  const rows = Number(await borealis.locator('.gcount').innerText());
  await borealis.locator('.srow').first().click();
  await expect(borealis.locator('.srow').first()).toHaveAttribute('aria-current', 'page');
  await expect(main(page).getByRole('heading', { level: 1 })).toHaveText(
    await borealis.locator('.srow .st').first().innerText(),
  );
  await page.keyboard.press('Control+n');
  await expect(main(page).locator('.say')).toHaveText(
    `Start a session with ${named.alpha} in Borealis.`,
  );
  await type(page, '[[say Made from the keyboard.]]');
  await expect(said(page, 'Made from the keyboard.')).toBeVisible(TURN);
  await expect(openRow(borealis)).toBeVisible();
  await expect(borealis.locator('.gcount')).toHaveText(String(rows + 1));
});

test('queued messages can be edited and removed, and then run', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to queue.');
  await type(page, '[[tool 10 | Checking.]] [[say First done.]]');
  await expect(statusLine(page)).toContainText('sleep 10 && echo rig-tool-finished', TURN);

  const tray = main(page).getByRole('group', { name: 'Queued messages' });
  await type(page, '[[say Second.]]', 'Control+Enter');
  await expect(tray.locator('.qi')).toHaveCount(1);
  await field(page).fill('[[say Dropped.]]');
  await main(page).getByRole('button', { name: 'Queue', exact: true }).click();
  await expect(tray.locator('.qt')).toHaveText(['[[say Second.]]', '[[say Dropped.]]']);
  await picture(page, 'queue');

  const first = tray.locator('.qi').filter({ hasText: 'Second' });
  await first.getByRole('button', { name: 'Edit the queued message' }).click();
  await expect(field(page)).toHaveValue('[[say Second.]]');
  await field(page).fill('[[say Second, edited.]]');
  await field(page).press('Enter');
  await expect(tray.locator('.qt').filter({ hasText: 'Second, edited.' })).toBeVisible();
  await expect(field(page)).toHaveValue('');

  const second = tray.locator('.qi').filter({ hasText: 'Dropped' });
  await second.getByRole('button', { name: 'Remove the queued message' }).click();
  await expect(tray.locator('.qt')).toHaveText(['[[say Second, edited.]]']);

  await expect(said(page, 'Second, edited.')).toBeVisible(TURN);
  await expect(tray).toBeHidden();
  await turnOver(page);
  await expect(main(page).locator('.row.me .bubble')).toHaveText([
    '[[say Ready to queue.]]',
    '[[tool 10 | Checking.]] [[say First done.]]',
    '[[say Second, edited.]]',
  ]);
  await expect(main(page).getByText(/Dropped/)).toHaveCount(0);
});

test('a message that Hermes refuses says why, and Send again sends it', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to be refused.');
  const session = await openRow(sessions(page)).getAttribute('data-session');
  await type(page, '[[tool 15 | Checking.]]');
  await expect(statusLine(page)).toContainText('sleep 15 && echo rig-tool-finished', TURN);
  // As many as Hermes holds for one session.
  await fillQueue(session!, 'alpha', 32);

  await type(page, '[[say One too many.]]', 'Control+Enter');
  const why = main(page).locator('.sent-why');
  await expect(why).toHaveText('Not sent · Too many messages are waiting', TURN);
  await picture(page, 'refused');

  // The first line of the held messages answers for them all.
  await expect(said(page, 'Held 0.')).toBeVisible(TURN);
  await turnOver(page);
  await main(page).getByRole('button', { name: 'Send again' }).click();
  await expect(said(page, 'One too many.')).toBeVisible(TURN);
  await expect(why).toHaveCount(0);
  await expect(said(page, '[[say One too many.]]')).toHaveCount(1);
});

test('a turn that fails leaves one line that says why, and a press shows what was said', async ({
  live: page,
  site,
}) => {
  await newSession(page, 'Atlas', 'Ready to fail.');
  await type(page, '[[fail 429 | Your usage limit has been reached. | 7200]]');
  const line = main(page).getByRole('button', { name: /^Failed · custom is rate limiting · resets / });
  await expect(line).toBeVisible(TURN);
  await turnOver(page);
  // No sentence of the error stands as a reply.
  await expect(main(page).getByText(/HTTP 429/)).toHaveCount(0);

  await line.click();
  await expect(said(page, 'HTTP 429: Your usage limit has been reached.')).toBeInViewport();
  await picture(page, 'failed');
  await line.click();
  await expect(main(page).getByText(/HTTP 429/)).toHaveCount(0);

  // A core that did not see the turn reads the line from the history.
  const id = await openRow(project(page, 'Atlas')).getAttribute('data-session');
  const fresh = await startCore(['--gateway', fromRecipe('ORTZI_GATEWAY')]);
  try {
    await page.goto(`${site}/?bridge=${encodeURIComponent(fresh.address)}`);
    await botRow(page, named.alpha).click();
    await project(page, 'Atlas').locator(`.srow[data-session="${id}"]`).click();
    await expect(line).toBeVisible(TURN);
  } finally {
    await fresh.stop();
  }
});

test('Stop holds the queue, and Resume runs it', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to stop.');
  await type(page, '[[stream 40 0.25]]');
  await expect(main(page).getByText(/part1 part2/)).toBeVisible(TURN);
  await type(page, '[[say Later.]]', 'Control+Enter');
  await expect(main(page).getByRole('group', { name: 'Queued messages' })).toBeVisible();

  await stopButton(page).click();
  const held = main(page).getByRole('group', { name: 'Queue held' });
  await expect(held).toContainText('[[say Later.]]');
  await expect(stopButton(page)).toBeHidden();
  await expect(statusLine(page)).toBeHidden();
  // The gateway lists a session with a held queue as starting: it must not look as if it works.
  await page.waitForTimeout(PAST_A_LISTING_MS);
  await expect(statusLine(page)).toBeHidden();
  await expect(stopButton(page)).toBeHidden();
  await expect(openRow(sessions(page))).toHaveAttribute('data-mark', 'none');
  await expect(main(page).getByText(/part40/)).toHaveCount(0);
  await expect(said(page, 'Later.')).toHaveCount(0);
  await picture(page, 'held-queue');

  await held.getByRole('button', { name: 'Resume' }).click();
  await expect(said(page, 'Later.')).toBeVisible(TURN);
  await expect(held).toBeHidden();
  await turnOver(page);
});

test('an approval shows its command, needs him, and can be denied', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to clean.');
  // The turn goes on after the answer, for long enough to see the composer then.
  await type(page, '[[run e2e | About to clean.]] [[stream 20 0.3]]');

  const card = main(page).getByRole('group', { name: 'Approval waiting for you' });
  await expect(card.locator('.req-cmd')).toContainText('rm -rf ./ortzi-rig-scratch-e2e', TURN);
  await expect(needsButton(page)).toHaveAccessibleName('Needs you: 1');
  const row = openRow(sessions(page));
  await expect(row.getByRole('img', { name: 'Needs you' })).toBeVisible();
  await expectCalm(page, `Message ${named.alpha}`);
  await picture(page, 'approval');
  await needsButton(page).click();
  await expect(page.getByRole('dialog', { name: 'Needs you' })).toContainText(named.alpha);
  await page.keyboard.press('Escape');

  await card.getByRole('button', { name: 'Deny' }).click();
  await expect(card).toBeHidden();
  await expectSteering(page, named.alpha);
  await expect(needsButton(page)).toHaveCount(0);
  await expect(row.getByRole('img', { name: 'Needs you' })).toHaveCount(0);
  await expect(main(page).locator('.row.receipt')).toContainText('Denied');
  await expect(main(page).getByText(/part20/)).toBeVisible(TURN);
  await turnOver(page);
});

test('a question shows its choices, and a click answers it', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to choose.');
  await type(page, '[[ask Which colour? | red | blue]]');

  const card = main(page).getByRole('group', { name: 'Question waiting for you' });
  await expect(card.getByRole('heading', { name: 'Which colour?' })).toBeVisible(TURN);
  // Hermes marks the first choice as the one that the bot recommends.
  await expect(card.locator('.req-body').getByRole('button')).toHaveText([/^red/, 'blue']);
  await expect(needsButton(page)).toHaveAccessibleName('Needs you: 1');
  await expectCalm(page, 'Another answer');
  await picture(page, 'question');

  await card.getByRole('button', { name: 'blue', exact: true }).click();
  await expect(card).toBeHidden();
  await expect(needsButton(page)).toHaveCount(0);
  await expect(main(page).locator('.row.receipt')).toContainText('Answered: blue');
  await expect(main(page).getByText(/rig: done\./)).toBeVisible(TURN);
  await turnOver(page);
});

test('a typed answer answers a question', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to hear.');
  await type(page, '[[ask Which colour? | red | blue]]');

  const card = main(page).getByRole('group', { name: 'Question waiting for you' });
  await expect(card.getByRole('heading', { name: 'Which colour?' })).toBeVisible(TURN);
  await expectCalm(page, 'Another answer');
  await type(page, 'green');

  await expect(card).toBeHidden();
  await expect(needsButton(page)).toHaveCount(0);
  await expect(main(page).locator('.row.receipt')).toContainText('Answered: green');
  // The gateway took it: the tool hands it to the model, which says it back.
  await expect(main(page).getByText(/rig: done\..*green/)).toBeVisible(TURN);
  await turnOver(page);
});

/** Made up. The gateway side is asked whether it came, never for what it is. */
const VALUE = 'made-up-7f3a';
const rigHome = (path: string) => `${ROOT}.rig/homes/${fromRecipe('ORTZI_RIG')}/${path}`;
const waiting = (page: Page) => main(page).getByRole('group', { name: /waiting for you$/ });
const lastReceipt = (page: Page) => main(page).locator('.row.receipt').last();

/** Types to where the cursor is, which is the masked field of the card, and presses Enter. */
async function giveSecret(page: Page, label: string) {
  const masked = waiting(page).getByLabel(label, { exact: true });
  await expect(masked).toHaveAttribute('type', 'password', TURN);
  await expect(masked).toBeFocused();
  await page.keyboard.type(VALUE);
  await picture(page, label.toLowerCase().replaceAll(' ', '-'));
  await page.keyboard.press('Enter');
}

/** The turn went on with what he gave, and no page shows it. */
async function wentOn(page: Page, receipt: string, result: string | RegExp) {
  await expect(lastReceipt(page)).toContainText(receipt, TURN);
  await expect(main(page).getByText(/rig: done\./).last()).toContainText(result, TURN);
  await turnOver(page);
  expect(await page.content()).not.toContain(VALUE);
}

test('a key goes to the gateway, or he skips it', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready for a key.');
  const stored = (number: number) =>
    existsSync(rigHome('profiles/alpha/.env')) &&
    new RegExp(`^RIG_EXAMPLE_API_KEY_${number}=.`, 'm').test(
      readFileSync(rigHome('profiles/alpha/.env'), 'utf8'),
    );
  await type(page, '[[key 1]]');
  await expect(waiting(page)).toContainText('RIG_EXAMPLE_API_KEY_1', TURN);
  await giveSecret(page, 'Value');
  await wentOn(page, 'Key sent', '"success": true');
  expect(stored(1)).toBe(true);

  await type(page, '[[key 2]]');
  await waiting(page).getByRole('button', { name: 'Skip' }).click(TURN);
  await wentOn(page, 'Skipped', '"success": true');
  expect(stored(2)).toBe(false);
});

test('a sudo password reaches the command that waits for it', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready for sudo.');
  // The stand-in is the one that runs, before the first command with it.
  await type(page, '[[sudo]]');
  await expect(main(page).getByText(/tools\/rig\/bin\/sudo/)).toBeVisible(TURN);
  await turnOver(page);
  await type(page, '[[sudo desk]]');
  await expect(waiting(page)).toContainText('sudo cat /etc/rig-desk.conf', TURN);
  await giveSecret(page, 'Password');
  await wentOn(page, 'Password sent', 'rig-sudo: a password came');
});

test('a password manager, a login and a code get what they need', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready for a vault.');
  await type(page, '[[vault unlock]]');
  await giveSecret(page, 'Master password');
  await wentOn(page, 'Password sent', '"success": true');
  expect(existsSync(rigHome('os/home/rig-vault-unlocked'))).toBe(true);

  await type(page, '[[page login]] [[vault save_login]]');
  await expect(waiting(page).getByRole('heading')).toContainText('wants to save a login', TURN);
  await waiting(page).getByLabel('Email or user name').fill('someone@example.com');
  await waiting(page).getByLabel('Password').click();
  await page.keyboard.type(VALUE);
  await picture(page, 'login');
  await waiting(page).getByRole('button', { name: 'Save login' }).click();
  await wentOn(page, 'Login sent', '"identifier": "someone@example.com"');

  await type(page, '[[page code]] [[vault enter_code]]');
  await giveSecret(page, 'Code');
  await wentOn(page, 'Code sent', '"filled_fields": 1');
});

test('several choices go together, and a guarded file asks each time', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to pick.');
  await type(page, '[[pick Which ones? | Android | macOS | Linux]]');
  const card = waiting(page);
  await card.getByRole('checkbox', { name: 'macOS' }).click(TURN);
  await card.getByRole('checkbox', { name: 'Linux' }).click();
  await picture(page, 'many');
  await card.getByRole('button', { name: 'Send' }).click();
  await wentOn(page, 'Answered: macOS, Linux', /"macOS", "Linux"/);

  await type(page, '[[write AGENTS.md | A rule.]]');
  await expect(card.getByRole('heading')).toContainText('wants to edit a file', TURN);
  await expect(card).toContainText('AGENTS.md');
  await expect(card.locator('.req-body').getByRole('button')).toHaveText([/^Allow once/, 'Deny']);
  await picture(page, 'edit');
  await card.getByRole('button', { name: 'Deny' }).click();
  await wentOn(page, 'Denied', 'denied by the user');
});

test('questions that another client asked for come one after another', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready for three.');
  const id = await openRow(sessions(page)).getAttribute('data-session');
  const leave = await sendAsAnother(id!, 'alpha', '[[ask First? | a | b || Second? || Third? | x | y]]');
  const card = waiting(page);
  await expect(card).toContainText('1 of 3', TURN);
  await picture(page, 'three');
  await card.getByRole('button', { name: 'b', exact: true }).click();
  await expect(card).toContainText('2 of 3', TURN);
  await type(page, 'Words');
  await expect(card).toContainText('3 of 3', TURN);
  await card.getByRole('button', { name: 'y', exact: true }).click();
  await wentOn(page, 'Answered: y', '"user_response": "Words"');
  leave();
});

test('an idle session can be archived and brought back', async ({ live: page }) => {
  await newSession(page, 'Borealis', 'Ready to leave.');
  const borealis = project(page, 'Borealis');
  const row = openRow(borealis);
  const id = await row.getAttribute('data-session');
  const same = borealis.locator(`.srow[data-session="${id}"]`);
  const title = await same.locator('.st').innerText();

  await same.hover();
  await borealis.getByRole('button', { name: `Archive ${title}`, exact: true }).click();
  await expect(same).toHaveCount(0);
  const toast = page.getByRole('status').filter({ hasText: 'Archived' });
  await expect(toast).toContainText(title);
  // Past a listing: it is gone on the gateway too, not only on screen.
  await page.waitForTimeout(PAST_A_LISTING_MS);
  await expect(same).toHaveCount(0);

  await toast.getByRole('button', { name: 'Undo' }).click();
  await expect(same).toBeVisible();
  await page.waitForTimeout(PAST_A_LISTING_MS);
  await expect(same).toBeVisible();
});

test('a change of effort is kept', async ({ live: page }) => {
  await newSession(page, 'Atlas', 'Ready to think.');
  await expect(chipModel(page)).toHaveText('fake-model');
  await expect(chipEffort(page)).toHaveText('High');
  await chip(page).click();
  const effort = dropDown(page).getByRole('slider', { name: 'Effort' });
  await expect(effort).toBeFocused();
  // Which levels there are is the gateway's to say: down to the one that this is about.
  for (let i = 0; i < 9; i++) {
    if ((await effort.getAttribute('aria-valuetext')) === 'Low') break;
    await page.keyboard.press('ArrowLeft');
  }
  await expect(effort).toHaveAttribute('aria-valuetext', 'Low');
  await page.keyboard.press('Enter');
  await expect(dropDown(page)).toBeHidden();
  await expect(chipEffort(page)).toHaveText('Low');

  await page.reload();
  await expect(said(page, 'Ready to think.')).toBeVisible();
  await expect(chipEffort(page)).toHaveText('Low');
});

test('approvals chosen in the drop-down are what the gateway holds', async ({
  live: page,
  site,
}) => {
  const mode = () => dropDown(page).getByRole('radiogroup', { name: /^Approvals/ });
  const choice = (name: string) => mode().getByRole('radio', { name, exact: true });
  /**
   * The chip says that the approvals are Off, and shows the mark of the provider that serves the
   * model: the rig's is Hermes's own `custom`, which has no drawing, so the first letter.
   */
  const saysOff = async () => {
    await expect(chip(page)).toHaveAccessibleName(/provider Custom.*approvals Off$/);
    await expect(chip(page).locator('.pmark')).toHaveAttribute('data-letter', 'C');
  };
  /** The row of the card, which says the choice in use and opens the page. */
  const row = () => dropDown(page).getByRole('button', { name: /^Approvals/ });
  /** Takes a choice in the chat on screen, and closes the drop-down. */
  const approve = async (name: string) => {
    await chip(page).click();
    await row().click();
    await choice(name).click();
    await expect(row()).toContainText(name);
    await page.keyboard.press('Escape');
    await expect(dropDown(page)).toBeHidden();
  };

  await newSession(page, 'Atlas', 'Ready to be trusted.');
  const id = await openRow(project(page, 'Atlas')).getAttribute('data-session');
  await approve('Off'); // this chat's own switch
  await saysOff();

  // The bot's mode, from its bot chat: another than the one that it has.
  await botRow(page, named.alpha).click();
  await page.keyboard.press('Control+Shift+A');
  const was = (await mode().getByRole('radio', { checked: true }).getAttribute('aria-label'))!;
  await page.keyboard.press('Escape');
  const other = was === 'Manual' ? 'Smart' : 'Manual';
  await approve(other);

  // A core that never heard of either choice reads both from the gateway.
  const fresh = await startCore(['--gateway', fromRecipe('ORTZI_GATEWAY')]);
  try {
    await page.goto(`${site}/?bridge=${encodeURIComponent(fresh.address)}`);
    await botRow(page, named.alpha).click();
    await chip(page).click();
    await expect(row()).toContainText(other, TURN);
    await page.keyboard.press('Escape');
    await approve(was); // the rig's bot is as it was, for the tests after this one

    await project(page, 'Atlas').locator(`.srow[data-session="${id}"]`).click();
    await expect(said(page, 'Ready to be trusted.')).toBeVisible(TURN);
    await saysOff();
  } finally {
    await fresh.stop();
  }
});

/**
 * A second model for the bot `alpha`, from the same stand-in, in the rig's own throwaway home.
 * The core lists the models once a connection, so this comes before the core of the test.
 */
function offerAnotherModel() {
  const config = `${ROOT}.rig/homes/${fromRecipe('ORTZI_RIG')}/profiles/alpha/config.yaml`;
  const text = readFileSync(config, 'utf8');
  // The hook can run again in one rig, and the file must name the model once.
  if (text.includes('fake-other:')) return;
  const port = /base_url: http:\/\/127\.0\.0\.1:(\d+)/.exec(text)![1];
  appendFileSync(
    config,
    `
providers:
  second:
    base_url: http://localhost:${port}/v1
    api_key: fake
    discover_models: false
    models:
      fake-other:
        context_length: 131072
`,
  );
}

test.describe('with a second model on the gateway', () => {
  test.beforeAll(offerAnotherModel);

  test('another model in a chat is the one that the gateway takes', async ({
    live: page,
    site,
  }) => {
    await newSession(page, 'Atlas', 'Ready to switch.');
    await expect(chipModel(page)).toHaveText('fake-model');
    await chip(page).click();
    await dropDown(page).getByRole('button', { name: 'fake-model' }).click();
    await page.keyboard.type('other');
    await dropDown(page).getByRole('option', { name: /fake-other/ }).click();
    await page.keyboard.press('Escape');
    await expect(chipModel(page)).toHaveText('fake-other');
    await expect(chipEffort(page)).toHaveText('High');

    // A core that never heard of the choice reads it from the gateway.
    const id = await openRow(project(page, 'Atlas')).getAttribute('data-session');
    const fresh = await startCore(['--gateway', fromRecipe('ORTZI_GATEWAY')]);
    try {
      await page.goto(`${site}/?bridge=${encodeURIComponent(fresh.address)}`);
      await botRow(page, named.alpha).click();
      await project(page, 'Atlas').locator(`.srow[data-session="${id}"]`).click();
      await expect(said(page, 'Ready to switch.')).toBeVisible(TURN);
      await expect(chipModel(page)).toHaveText('fake-other');
      await expect(chipEffort(page)).toHaveText('High');
    } finally {
      await fresh.stop();
    }
  });
});

test('the UI says when the gateway is gone, and keeps the bots', async ({ live: page }) => {
  execFileSync('just', ['rig-down', fromRecipe('ORTZI_RIG')], { cwd: ROOT, stdio: 'ignore' });
  const line = page.getByRole('status', { name: 'Connection' });
  await expect(line).toContainText('Offline', { timeout: 30_000 });
  for (const id of RIG_BOTS) await expect(botRow(page, named[id])).toBeVisible();
});
