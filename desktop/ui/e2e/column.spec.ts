import { botRow, expect, test } from './harness';
import type { Page } from '@playwright/test';

const column = (page: Page) => page.getByRole('complementary', { name: 'Sessions' });
const columnWidth = async (page: Page) => (await page.locator('.col2').boundingBox())?.width ?? 0;

test('a bot without sessions has no column and the chat starts at 72 px', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect.poll(() => columnWidth(app)).toBe(280);

  await botRow(app, 'Civic').click();
  await expect.poll(async () => (await app.getByRole('main').boundingBox())!.x).toBe(72);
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

test('⌘\\ closes the column for one bot only, and the header carries the way back', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect.poll(() => columnWidth(app)).toBe(280);
  await app.keyboard.press('Meta+\\');
  await expect.poll(() => columnWidth(app)).toBe(0);
  const crumbs = app.getByRole('navigation', { name: 'Breadcrumb' });
  await expect(crumbs).toContainText('Orbit');

  await botRow(app, 'Juno').click();
  await expect.poll(() => columnWidth(app)).toBe(280);

  await botRow(app, 'Orbit').click();
  await expect.poll(() => columnWidth(app)).toBe(0);
  await crumbs.getByRole('button', { name: 'Orbit' }).click();
  await expect.poll(() => columnWidth(app)).toBe(280);
});

test('the filter narrows the sessions and Esc clears it', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const filter = column(app).getByRole('textbox', { name: 'Filter sessions' });
  await filter.fill('no such session');
  await expect(column(app)).toContainText('No session matches “no such session”.');
  await app.keyboard.press('Escape');
  await expect(filter).toHaveValue('');
});

test('quiet rows do not hide activity below the fold', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  const jump = column(app).locator('.jump');
  await expect(jump).toBeVisible();
  const name = (await jump.locator('span').first().textContent())!;
  await jump.click();
  await expect(column(app).getByRole('region', { name }).locator('.ghw')).toBeInViewport();
});
