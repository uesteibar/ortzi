// Live desktop proof of the MCP connection card against a real Hermes v1.1.3+ rig:
// card -> wrong key typed without clicking -> Enter -> failed + Try again -> good key ->
// connected + receipt, plus full leak check across DOM, storage, transcript, and rig logs.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Locator, Page } from '@playwright/test';
import type { Push } from '../src/core/types';
import { botRow, expect, expectCalm, startCore, test as base } from './harness';

const ROOT = fileURLToPath(new URL('../../..', import.meta.url));
const TURN = { timeout: 45_000 };
const RIG_BOTS = ['alpha', 'beta', 'default'] as const;
type Names = Record<(typeof RIG_BOTS)[number], string>;

function fromRecipe(name: string) {
  const value = process.env[name];
  if (!value) throw new Error('Run this with: just desktop-rig-e2e v1.1.3');
  return value;
}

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

let named: Names;

const test = base.extend<{ live: Page }>({
  live: async ({ page, site, problems }, use) => {
    void problems;
    const core = await startCore(['--gateway', fromRecipe('ORTZI_GATEWAY')]);
    try {
      named = await botNames(core.address);
      await page.goto(`${site}/?bridge=${encodeURIComponent(core.address)}`);
      for (const id of RIG_BOTS) await expect(botRow(page, named[id])).toBeVisible();
      await botRow(page, named.alpha).click();
      await expect(sessions(page).getByRole('region', { name: 'Atlas' })).toBeVisible();
      await use(page);
    } finally {
      await core.stop();
    }
  },
});

test.describe.configure({ timeout: 120_000 });

const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const sessions = (page: Page) => page.getByRole('complementary', { name: 'Sessions' });
const project = (page: Page, name: string) => sessions(page).getByRole('region', { name });
const openRow = (within: Locator) => within.locator('.srow[aria-current="page"]');
const card = (page: Page) => main(page).getByRole('group', { name: /waiting for you$/ });
const receipt = (page: Page) => main(page).locator('.row.receipt').last();
const statusLine = (page: Page) => page.locator('.status');
const said = (page: Page, text: string) => main(page).getByText(text, { exact: true });

function walkFiles(dir: string, out: string[] = []): string[] {
  let entries: string[];
  try {
    entries = readdirSync(dir);
  } catch {
    return out;
  }
  for (const name of entries) {
    const full = join(dir, name);
    let st;
    try {
      st = statSync(full);
    } catch {
      continue;
    }
    if (st.isDirectory()) walkFiles(full, out);
    else if (st.isFile() && st.size < 20_000_000) out.push(full);
  }
  return out;
}

test('connection card on a rig: real input without clicking, failed + retry, connected, zero leaks', async ({
  live: page,
}) => {
  await project(page, 'Atlas').locator('.gh').hover();
  await project(page, 'Atlas')
    .getByRole('button', { name: `New session in ${named.alpha} › Atlas` })
    .click();
  await expect(main(page).getByRole('heading', { name: 'New session' })).toBeVisible();
  await field(page).click();
  await field(page).fill('[[say Ready.]]');
  await field(page).press('Enter');
  await expect(said(page, 'Ready.')).toBeVisible(TURN);
  await expect(statusLine(page)).toBeHidden(TURN);
  await expect(openRow(project(page, 'Atlas'))).toBeVisible();

  const wrongKey = 'wrong-rig-ui-3a7f';
  const goodKey = 'good-rig-ui-8e4c';

  await field(page).click();
  await field(page).fill('[[connect riglinear | RIG_LINEAR_API_KEY]]');
  await field(page).press('Enter');

  const asked = card(page);
  await expect(asked).toBeVisible(TURN);
  await expect(asked.getByRole('heading')).toHaveText(`${named.alpha} wants to add riglinear`);
  await expectCalm(page, `Message ${named.alpha}`);

  // Focus must already be in the masked field: type and press Enter WITHOUT clicking first.
  const keyInput = asked.getByLabel('RIG_LINEAR_API_KEY', { exact: true });
  await expect(keyInput).toHaveAttribute('type', 'password');
  await expect(keyInput).toBeFocused();
  await page.keyboard.type(wrongKey);
  await page.keyboard.press('Enter');

  // Must not queue or send in chat.
  await expect(page.getByRole('group', { name: 'Queued messages' })).toHaveCount(0);
  await expect(asked.locator('.req-why.req-bad')).toContainText('It did not connect:', TURN);

  // Field comes back empty and focused for Try again.
  const retryInput = asked.getByLabel('RIG_LINEAR_API_KEY', { exact: true });
  await expect(retryInput).toHaveValue('');
  await expect(retryInput).toBeFocused();
  await page.keyboard.type(goodKey);
  await page.keyboard.press('Enter');

  await expect(asked).toBeHidden(TURN);
  await expect(receipt(page)).toContainText('Key sent · riglinear added, 2 tools', TURN);
  await expect(statusLine(page)).toBeHidden(TURN);

  // Check nothing leaked into DOM or storage.
  const dom = await page.content();
  expect(dom).not.toContain(wrongKey);
  expect(dom).not.toContain(goodKey);
  const stored = await page.evaluate(() => JSON.stringify({ ...localStorage, ...sessionStorage }));
  expect(stored).not.toContain(wrongKey);
  expect(stored).not.toContain(goodKey);

  // Grep every file in the rig home for the made-up keys: goodKey may appear ONLY in profiles/alpha/.env.
  const rigName = process.env.ORTZI_RIG;
  if (rigName) {
    const rigHome = join(ROOT, '.rig', 'homes', rigName);
    const allowedEnv = join(rigHome, 'profiles', 'alpha', '.env');
    const files = walkFiles(rigHome);
    const badHits: string[] = [];
    let sawGoodInEnv = false;
    for (const file of files) {
      let buf: Buffer;
      try {
        buf = readFileSync(file);
      } catch {
        continue;
      }
      if (buf.includes(wrongKey)) badHits.push(`${file} (wrongKey)`);
      if (buf.includes(goodKey)) {
        if (file === allowedEnv) sawGoodInEnv = true;
        else badHits.push(`${file} (goodKey)`);
      }
    }
    expect(sawGoodInEnv).toBe(true);
    expect(badHits).toEqual([]);
  }
});
