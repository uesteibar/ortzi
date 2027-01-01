// The chip starts with the mark of the provider that serves the model. On the fixture Orbit's chat
// runs Opus 5.6 of Anthropic, and the one model of Homelab is of a provider with no mark.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const CONTROLS = 'Model, effort and approvals';
const chip = (app: Page) => app.getByTitle(CONTROLS, { exact: true });
const picker = (app: Page) => app.getByRole('dialog', { name: CONTROLS, exact: true });
const mark = (app: Page) => chip(app).locator('.pmark');

async function take(app: Page, model: string) {
  await chip(app).click();
  await picker(app).locator('.cc-model').click();
  await picker(app).getByRole('textbox').fill(model);
  await picker(app).getByRole('option').filter({ hasText: model }).click();
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
}

/** The chip names the provider to a screen reader, and draws its mark before the model's name. */
async function servedBy(app: Page, provider: string, sign: { mark: string } | { letter: string }) {
  await expect(chip(app)).toHaveAccessibleName(new RegExp(`provider ${provider},`));
  if ('mark' in sign) {
    await expect(mark(app)).toHaveAttribute('data-mark', sign.mark);
    await expect(mark(app).locator('svg path').first()).toBeAttached();
  } else {
    await expect(mark(app)).toHaveText(sign.letter);
  }
  const [drawn, name] = await Promise.all([
    mark(app).boundingBox(),
    chip(app).locator('.mdl').boundingBox(),
  ]);
  expect([drawn!.width, drawn!.height]).toEqual([13, 13]);
  expect(drawn!.x + drawn!.width).toBeLessThan(name!.x);
}

test('the mark follows the provider of the model that he takes', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await servedBy(app, 'Anthropic', { mark: 'claude' });

  await take(app, 'GPT-6.2 Sol');
  await servedBy(app, 'OpenAI', { mark: 'openai' });

  await take(app, 'Gemma 4 27B');
  await servedBy(app, 'OpenRouter', { mark: 'openrouter' });

  await take(app, 'Homelab 70B');
  await servedBy(app, 'Homelab', { letter: 'H' });
});

test('a new session has the mark, and the one of the model picked for it', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await app.keyboard.press('Control+n');
  await expect(app.getByRole('textbox', { name: 'Message' })).toHaveAttribute(
    'placeholder',
    'Message Orbit',
  );
  await servedBy(app, 'Anthropic', { mark: 'claude' });

  await take(app, 'GPT-6.2 Sol');
  await servedBy(app, 'OpenAI', { mark: 'openai' });
});
