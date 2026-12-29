import type { Page } from '@playwright/test';
import { expect, test } from './harness';

/** Opens what waits for him, from the Needs you panel. */
async function openWaiting(app: Page, title: RegExp) {
  await app.getByRole('button', { name: /^Needs you: \d/ }).click();
  await app.getByRole('dialog').getByRole('button', { name: title }).click();
}

const APPROVAL = /Orbit wants to run a command/;
const approvalCard = (app: Page) => app.getByRole('group', { name: 'Approval waiting for you' });
const receipt = (app: Page) => app.getByRole('main').locator('.row.receipt').last();

async function expectAllowed(app: Page) {
  await expect(approvalCard(app)).toBeHidden();
  await expect(receipt(app)).toContainText('Allowed once');
  await expect(app.getByRole('button', { name: 'Needs you: 1' })).toBeVisible();
}

test('the approval card shows the command and Allow once answers it by mouse', async ({ app }) => {
  await openWaiting(app, APPROVAL);
  const card = approvalCard(app);
  await expect(card).toContainText('git push --force-with-lease origin mer-377');
  await expect(card).toContainText('The branch is rebased.');
  await card.getByRole('button', { name: /^Allow once/ }).click();
  await expectAllowed(app);
});

test('Ctrl ↵ allows once, also from the composer with text in it', async ({ app }) => {
  await openWaiting(app, APPROVAL);
  await expect(approvalCard(app)).toBeVisible();
  const field = app.getByRole('textbox', { name: 'Message' });
  await field.fill('not to be queued');
  await field.press('Control+Enter');
  await expectAllowed(app);
  await expect(field).toHaveValue('not to be queued');
  await expect(app.getByRole('group', { name: 'Queued messages' })).toBeHidden();
});

test('⌘↵ allows once', async ({ app }) => {
  await openWaiting(app, APPROVAL);
  await expect(approvalCard(app)).toBeVisible();
  await app.keyboard.press('Meta+Enter');
  await expectAllowed(app);
});

test('a choice answers the question and leaves a receipt', async ({ app }) => {
  await openWaiting(app, /car inspection/);
  const card = app.getByRole('group', { name: 'Question waiting for you' });
  await expect(card).toContainText('Which slot do I book for the car inspection?');
  await card.getByRole('button', { name: 'Fri 8 Jan, 12:00' }).click();
  await expect(card).toBeHidden();
  await expect(receipt(app)).toContainText('Answered: Fri 8 Jan, 12:00');
});

test('the composer answers the question with other words', async ({ app }) => {
  await openWaiting(app, /car inspection/);
  const field = app.getByRole('textbox', { name: 'Message' });
  await expect(field).toHaveAttribute('placeholder', 'Another answer');
  await field.fill('Ask again in January');
  await field.press('Enter');
  await expect(receipt(app)).toContainText('Answered: Ask again in January');
});
