import { botRow, expect, test } from './harness';
import { changeRoster } from './marks';
import type { Page } from '@playwright/test';

const column = (page: Page) => page.getByRole('complementary', { name: 'Sessions' });
const columnWidth = async (page: Page) => (await page.locator('.col2').boundingBox())?.width ?? 0;

/** The width of the open column. */
const COLUMN_PX = 252;

test('the chat starts after the columns, and a bot without sessions has none', async ({ app }) => {
  const chatStart = async () => (await app.getByRole('main').boundingBox())!.x;
  await botRow(app, 'Orbit').click();
  await expect.poll(() => columnWidth(app)).toBe(COLUMN_PX);
  await expect.poll(chatStart).toBe(332);
  await app.keyboard.press('Meta+b');
  await expect.poll(chatStart).toBe(524);
  await app.keyboard.press('Meta+b');

  await botRow(app, 'Civic').click();
  await expect.poll(chatStart).toBe(80);
  await expect(app.getByRole('button', { name: 'New session', exact: true })).toBeVisible();
});

test('a project collapses, keeps its count and mark, and stays so after a reload', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const project = column(app).getByRole('region', { name: 'Meridian' });
  const header = project.locator('.gh');
  const rows = project.locator('.srow');
  await expect(rows.first()).toBeVisible();

  await header.click();
  await expect(header).toHaveAttribute('aria-expanded', 'false');
  await expect(rows.first()).toBeHidden();
  await expect(header).toContainText('41');
  await expect(header.getByRole('img')).toHaveCount(1);

  await app.reload();
  await expect(header).toHaveAttribute('aria-expanded', 'false');
  await expect(rows.first()).toBeHidden();
  await expect(header).toContainText('41');
});

test('collapsing the projects does not shift the column sideways', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const headers = column(app).locator('.gh');
  await expect(headers.first()).toBeVisible();
  for (const header of await headers.all()) await header.click();
  await expect.poll(() => app.locator('.col2').evaluate((node) => node.scrollLeft)).toBe(0);
});

test('⌘. closes the column for one bot only, and the header carries the way back', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect.poll(() => columnWidth(app)).toBe(COLUMN_PX);
  await app.keyboard.press('Meta+.');
  await expect.poll(() => columnWidth(app)).toBe(0);
  const crumbs = app.getByRole('navigation', { name: 'Breadcrumb' });
  await expect(crumbs).toContainText('Orbit');

  await botRow(app, 'Juno').click();
  await expect.poll(() => columnWidth(app)).toBe(COLUMN_PX);

  await botRow(app, 'Orbit').click();
  await expect.poll(() => columnWidth(app)).toBe(0);
  await crumbs.getByRole('button', { name: 'Orbit' }).click();
  await expect.poll(() => columnWidth(app)).toBe(COLUMN_PX);
});

test('an empty project shows its header, and its "+" starts a session there', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const project = column(app).getByRole('region', { name: 'Atlas' });
  const header = project.locator('.gh');
  const plus = project.getByRole('button', { name: 'New session in Orbit › Atlas' });
  await expect(header).toBeVisible();
  await expect(project.locator('.srow')).toHaveCount(0);

  await expect(plus).toHaveCSS('opacity', '0');
  await header.focus();
  await expect(plus).toHaveCSS('opacity', '1');
  await header.blur();
  await header.hover();
  await expect(plus).toHaveCSS('opacity', '1');

  await plus.click();
  await expect(app.getByRole('main').locator('.say')).toHaveText(
    'Start a session with Orbit in Atlas.',
  );
  await expect(app.getByRole('textbox', { name: 'Message' })).toBeFocused();
});

test('a filter keeps an empty project only when it names it', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const filter = column(app).getByRole('textbox', { name: 'Filter sessions' });
  const empty = column(app).getByRole('region', { name: 'Atlas' });

  await filter.fill('atl');
  await expect(empty).toBeVisible();
  await expect(column(app)).not.toContainText('No session matches');

  await filter.fill('no such session');
  await expect(empty).toHaveCount(0);
});

test('the filter narrows the sessions and Esc clears it', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const filter = column(app).getByRole('textbox', { name: 'Filter sessions' });
  const mer378 = column(app).locator('.srow', { hasText: 'MER-378' });
  const mer377 = column(app).locator('.srow', { hasText: 'MER-377' });
  await expect(mer378).toBeVisible();
  await expect(mer377).toBeVisible();

  await filter.fill('MER-378');
  await expect(mer378).toBeVisible();
  await expect(mer377).toHaveCount(0);

  await filter.fill('no such session');
  await expect(column(app)).toContainText('No session matches “no such session”.');
  await app.keyboard.press('Escape');
  await expect(filter).toHaveValue('');
  await expect(mer377).toBeVisible();
});

test('a sign takes the place of the time, and the title stays where it is', async ({
  page,
  app,
  core,
}) => {
  const roster = await changeRoster(page, core);
  await app.reload();
  await botRow(app, 'Orbit').click();
  const row = column(app).locator('.srow', { hasText: 'MER-366' });
  const time = row.locator('.sat');
  const title = async () => (await row.locator('.st').boundingBox())!;
  await expect(time).toHaveCSS('opacity', '1');
  const before = await title();

  roster.send((next) => {
    const orbit = next.bots.find((bot) => bot.id === 'orbit')!;
    const sessions = orbit.projects.flatMap((project) => project.sessions);
    sessions.find((session) => session.title.includes('MER-366'))!.mark = 'working';
  });
  await expect(row.getByRole('img', { name: 'Working' })).toBeVisible();
  await expect(time).toHaveCSS('opacity', '0');
  expect(await title()).toEqual(before);
});

test('quiet rows do not hide activity below the fold', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const jump = column(app).locator('.jump');
  await expect(jump).toBeVisible();
  const name = (await jump.locator('span').first().textContent())!;
  await jump.click();
  await expect(column(app).getByRole('region', { name }).locator('.ghw')).toBeInViewport();
});
