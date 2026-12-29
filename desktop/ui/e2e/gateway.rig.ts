// The live proof: the UI, the dev bridge and a rig gateway. `just desktop-rig-e2e` runs it and
// stops the rig also when a step fails. The bridge takes the rig's token from ORTZI_TOKEN.
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { botRow, expect, startCore, test } from './harness';

const ROOT = fileURLToPath(new URL('../../..', import.meta.url));

function fromRecipe(name: string) {
  const value = process.env[name];
  if (!value) throw new Error('Run this with: just desktop-rig-e2e');
  return value;
}

const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });
const statusLine = (page: Page) => page.locator('button.status');

/** Keeps every text the status line shows: a short turn's line is gone before a poll sees it. */
async function recordStatus(page: Page) {
  await page.evaluate(() => {
    const seen = ((window as { statuses?: string[] }).statuses = [] as string[]);
    new MutationObserver(() => {
      const text = document.querySelector('button.status > span:not([class])')?.textContent;
      if (text && seen.at(-1) !== text) seen.push(text);
    }).observe(document.body, { childList: true, subtree: true, characterData: true });
  });
  return () => page.evaluate(() => (window as { statuses?: string[] }).statuses ?? []);
}

test('the UI reads a rig gateway, talks to it, and says when it is gone', async ({
  page,
  site,
  problems,
}) => {
  void problems;
  test.setTimeout(120_000);
  const gateway = fromRecipe('ORTZI_GATEWAY');
  const rig = fromRecipe('ORTZI_RIG');
  const core = await startCore(['--gateway', gateway]);
  try {
    await page.goto(`${site}/?bridge=${encodeURIComponent(core.address)}`);
    for (const bot of ['alpha', 'beta', 'default']) await expect(botRow(page, bot)).toBeVisible();
    await expect(page.getByRole('status', { name: 'Connection' })).toBeHidden();

    await botRow(page, 'alpha').click();
    const sessions = page.getByRole('complementary', { name: 'Sessions' });
    const atlas = sessions.getByRole('region', { name: 'Atlas' });
    await expect(atlas.locator('.gcount')).toHaveText('2');
    await expect(
      sessions.getByRole('region', { name: 'Borealis' }).locator('.gcount'),
    ).toHaveText('1');

    await atlas.getByRole('button', { name: /Plan the atlas index/ }).click();
    await expect(main(page).getByText('[[say Noted: Plan the atlas index]]')).toBeVisible();
    await expect(main(page).getByText('Noted: Plan the atlas index', { exact: true })).toBeVisible();

    const statuses = await recordStatus(page);
    await field(page).fill('[[say Hello from the rig.]]');
    await field(page).press('Enter');
    await expect(main(page).getByText('[[say Hello from the rig.]]')).toBeVisible();
    await expect(main(page).getByText('Hello from the rig.', { exact: true })).toBeVisible();
    await expect(statusLine(page)).toBeHidden();
    expect(await statuses()).not.toEqual([]);

    // A steer during a tool call shows at once, and the turn ends with the reply below it.
    await field(page).fill('[[tool 8 | Running the tool first.]] [[say Done with the tool.]]');
    await field(page).press('Enter');
    await expect(statusLine(page)).toContainText('Running a command');
    await field(page).fill('Name the file atlas.md.');
    await field(page).press('Enter');
    const steer = main(page).locator('.row.me.steer').filter({ hasText: 'Name the file atlas.md.' });
    await expect(steer).toBeVisible();
    await expect(statusLine(page)).toContainText('Running a command');
    await expect(field(page)).toHaveValue('');
    const reply = main(page).getByText('Done with the tool.', { exact: true });
    await expect(reply).toBeVisible({ timeout: 30_000 });
    await expect(statusLine(page)).toBeHidden();
    expect((await steer.boundingBox())!.y).toBeLessThan((await reply.boundingBox())!.y);

    // Stop ends a running turn, long before its reply is through.
    await field(page).fill('[[stream 60 0.5]]');
    await field(page).press('Enter');
    await expect(main(page).getByText(/part1 part2/)).toBeVisible();
    const stop = main(page).getByRole('button', { name: 'Stop', exact: true });
    await stop.click();
    await expect(stop).toBeHidden();
    await expect(statusLine(page)).toBeHidden();
    await expect(main(page).getByText(/part60/)).toHaveCount(0);

    execFileSync('just', ['rig-down', rig], { cwd: ROOT, stdio: 'ignore' });
    const line = page.getByRole('status', { name: 'Connection' });
    await expect(line).toContainText('Offline', { timeout: 30_000 });
    for (const bot of ['alpha', 'beta', 'default']) await expect(botRow(page, bot)).toBeVisible();
  } finally {
    await core.stop();
  }
});
