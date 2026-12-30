import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const heading = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const finder = (app: Page) => app.getByRole('dialog', { name: 'Search' });
const back = (app: Page) => app.keyboard.press('Meta+BracketLeft');
const forward = (app: Page) => app.keyboard.press('Meta+BracketRight');

/** The bot chats of the first bots, one after the other. */
async function visit(app: Page, ...numbers: number[]) {
  for (const n of numbers) await app.keyboard.press(`Meta+${n}`);
}

/** Which keys the page took from the browser, in order. */
async function watchDefaults(app: Page) {
  await app.evaluate(() => {
    const taken: boolean[] = [];
    Object.assign(window, { taken });
    window.addEventListener('keydown', (e) => e.key !== 'Meta' && taken.push(e.defaultPrevented));
  });
  return () => app.evaluate(() => (window as unknown as { taken: boolean[] }).taken);
}

test('⌘[ goes back and ⌘] forward, and a new move drops the forward places', async ({ app }) => {
  await expect(heading(app)).toHaveText('Orbit');
  await visit(app, 2, 4);
  await expect(heading(app)).toHaveText('Civic');
  await back(app);
  await expect(heading(app)).toHaveText('Sentinel');
  await back(app);
  await expect(heading(app)).toHaveText('Orbit');
  await forward(app);
  await expect(heading(app)).toHaveText('Sentinel');

  await visit(app, 3);
  const third = await heading(app).textContent();
  await forward(app);
  await expect(heading(app)).toHaveText(third!);
  await back(app);
  await expect(heading(app)).toHaveText('Sentinel');
});

test('at either end the key does nothing, and it is never the browser’s', async ({ app }) => {
  const taken = await watchDefaults(app);
  const address = app.url();
  await back(app);
  await forward(app);
  await app.keyboard.press('Meta+k');
  await back(app);
  await expect(finder(app)).toBeVisible();
  await expect(heading(app)).toHaveText('Orbit');
  expect(app.url()).toBe(address);
  expect((await taken()).every(Boolean)).toBe(true);
});

test('an archived session that he opened is a place like any other', async ({ app }) => {
  await app.keyboard.press('Meta+k');
  await finder(app).getByRole('combobox').fill('MER-90');
  await finder(app).getByRole('option', { name: /MER-90/ }).click();
  await expect(heading(app)).toHaveText('MER-90 · Push notifications');
  await visit(app, 2);
  await expect(heading(app)).toHaveText('Sentinel');
  await back(app);
  await expect(heading(app)).toHaveText('MER-90 · Push notifications');
});

test('an archived session is skipped', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const wrapper = sessions(app).getByRole('region', { name: 'Meridian' }).locator('.srw.can').first();
  const name = await wrapper.locator('.st').innerText();
  const row = sessions(app).locator('.srow').filter({ hasText: name });
  await row.click();
  await expect(heading(app)).toHaveText(name);
  await visit(app, 2, 1);
  await row.focus();
  await app.keyboard.press('e');
  await expect(row).toHaveCount(0);
  await back(app);
  await expect(heading(app)).toHaveText('Sentinel');
  await back(app);
  await expect(heading(app)).toHaveText('Orbit');
  await forward(app);
  await expect(heading(app)).toHaveText('Sentinel');
});

test('the keys work from the composer, and a written draft is a place', async ({ app }) => {
  await visit(app, 4);
  await app.keyboard.press('Alt+n');
  await expect(heading(app)).toHaveText('New session');
  await field(app).fill('later');
  await visit(app, 2);
  await field(app).focus();
  await back(app);
  await expect(field(app)).toHaveValue('later');
  await field(app).focus();
  await back(app);
  await expect(heading(app)).toHaveText('Civic');
  await forward(app);
  await forward(app);
  await expect(heading(app)).toHaveText('Sentinel');
});

/** A key as another layout sends it: the character and the place of the key. */
const layoutKey = (app: Page, init: Record<'key' | 'code', string> & Record<string, unknown>) =>
  app.evaluate((init) => {
    const event = new KeyboardEvent('keydown', { ...init, bubbles: true, cancelable: true });
    (document.activeElement ?? document.body).dispatchEvent(event);
    return event.defaultPrevented;
  }, init);

test('on other layouts, the bracket typed or the bracket key counts', async ({ app }) => {
  await visit(app, 2, 4);
  // German: ⌥⌘5 types [, ⌥⌘6 types ].
  await layoutKey(app, { key: '[', code: 'Digit5', metaKey: true, altKey: true });
  await expect(heading(app)).toHaveText('Sentinel');
  await layoutKey(app, { key: ']', code: 'Digit6', metaKey: true, altKey: true });
  await expect(heading(app)).toHaveText('Civic');
  // German: the key left of the US ] types ü. Spanish: it is a dead key.
  await layoutKey(app, { key: 'ü', code: 'BracketLeft', metaKey: true });
  await expect(heading(app)).toHaveText('Sentinel');
  await layoutKey(app, { key: 'Dead', code: 'BracketLeft', metaKey: true });
  await expect(heading(app)).toHaveText('Orbit');
  // Where the bracket key types a text size key or another shortcut, it is not forward.
  for (const key of ['+', '=', '-', '_', '0']) {
    await layoutKey(app, { key, code: 'BracketRight', metaKey: true });
  }
  await layoutKey(app, { key: ']', code: 'Digit6', ctrlKey: true, altKey: true }); // AltGr types it
  await expect(heading(app)).toHaveText('Orbit');
});

test('the finder offers Back and Forward when there is somewhere to go', async ({ app }) => {
  const command = (name: string) => finder(app).getByRole('option', { name: new RegExp(`^${name} (⌘|Ctrl)`) });
  const search = async (text: string) => {
    await app.keyboard.press('Meta+k');
    await finder(app).getByRole('combobox').fill(text);
  };
  await search('back');
  await expect(command('Back')).toHaveCount(0);
  await app.keyboard.press('Escape');
  await visit(app, 2);
  await search('back');
  await command('Back').click();
  await expect(heading(app)).toHaveText('Orbit');
  await search('forward');
  await command('Forward').click();
  await expect(heading(app)).toHaveText('Sentinel');
});

test('Tab and ⇧Tab move in the finder as ↓ and ↑ do, and the focus stays', async ({ app }) => {
  for (const [keys, mode] of [
    ['Meta+k', 'Search'],
    ['Meta+Shift+n', 'New session: pick a place'],
  ] as const) {
    await app.keyboard.press(keys);
    const panel = app.getByRole('dialog', { name: mode });
    const rows = panel.getByRole('option');
    const input = panel.getByRole('combobox');
    await expect(rows.first()).toHaveAttribute('aria-selected', 'true');
    await app.keyboard.press('Shift+Tab');
    await expect(rows.first()).toHaveAttribute('aria-selected', 'true');
    await app.keyboard.press('Tab');
    await app.keyboard.press('Tab');
    await expect(rows.nth(2)).toHaveAttribute('aria-selected', 'true');
    await app.keyboard.press('Shift+Tab');
    await expect(rows.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect(input).toBeFocused();
    // Past the last row, as with ↓.
    const count = await panel.locator('button[role="option"]').count();
    for (let i = 0; i <= count; i++) await app.keyboard.press('Tab');
    await expect(panel.locator('button[role="option"]').last()).toHaveAttribute('aria-selected', 'true');
    // Also after a click beside the rows.
    await panel.locator('.f-foot').click();
    await app.keyboard.press('Shift+Tab');
    await expect(panel.locator('button[role="option"]').nth(count - 2)).toHaveAttribute('aria-selected', 'true');
    expect(await panel.evaluate((el) => el.contains(document.activeElement))).toBe(true);
    await app.keyboard.press('Escape');
  }
});
