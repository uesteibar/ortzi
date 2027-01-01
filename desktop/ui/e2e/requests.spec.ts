import type { Page } from '@playwright/test';
import { expect, expectCalm, expectSteering, test } from './harness';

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

test('Allow once comes first, and Deny stands at the far end', async ({ app }) => {
  await openWaiting(app, APPROVAL);
  const card = approvalCard(app);
  const buttons = card.locator('.req-body').getByRole('button');
  await expect(buttons).toHaveText([/^Allow once/, 'Always in this session', 'Deny']);
  const box = (await card.boundingBox())!;
  const [once, always, deny] = await Promise.all(
    (await buttons.all()).map(async (button) => (await button.boundingBox())!),
  );
  const left = once!.x - box.x;
  const right = box.x + box.width - (deny!.x + deny!.width);
  expect(Math.abs(left - right)).toBeLessThan(1);
  expect(deny!.x - (always!.x + always!.width)).toBeGreaterThan(always!.x - (once!.x + once!.width));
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

test('a choice answers the question and leaves a receipt', async ({ app }) => {
  await openWaiting(app, /car inspection/);
  const card = app.getByRole('group', { name: 'Question waiting for you' });
  await expect(card).toContainText('Which slot do I book for the car inspection?');
  await card.getByRole('button', { name: 'Fri 8 Jan, 12:00' }).click();
  await expect(card).toBeHidden();
  await expect(receipt(app)).toContainText('Answered: Fri 8 Jan, 12:00');
});

const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const button = (app: Page, name: string) =>
  app.getByRole('main').getByRole('button', { name, exact: true });

test('under an approval the composer is calm, and what he sends is queued', async ({ app }) => {
  await openWaiting(app, APPROVAL);
  await expect(approvalCard(app)).toBeVisible();
  await expectCalm(app, 'Message Orbit');

  await field(app).fill('Tag the release afterwards');
  await field(app).press('Enter');
  await expect(app.getByRole('group', { name: 'Queued messages' })).toContainText(
    'Tag the release afterwards',
  );
  await expect(approvalCard(app)).toBeVisible();

  await approvalCard(app).getByRole('button', { name: 'Deny' }).click();
  await expectSteering(app, 'Orbit');
});

test('under a question the composer is calm, and answers with other words', async ({ app }) => {
  await openWaiting(app, /car inspection/);
  await expectCalm(app, 'Another answer');
  await field(app).fill('Ask again in January');
  await expect(button(app, 'Answer')).toBeEnabled();
  await field(app).press('Enter');
  await expect(receipt(app)).toContainText('Answered: Ask again in January');
  await expectSteering(app, 'Juno');
});
