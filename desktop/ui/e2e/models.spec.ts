// A gateway lists its models after the draft may have opened, and then pushes a roster. The
// fixture has its models from the start, so each way to the core is made to hold them back.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';
import { installTauri } from './tauriFake';

const field = (page: Page) => page.getByRole('textbox', { name: 'Message' });
const CONTROLS = 'Model, effort and approvals';
const chip = (page: Page) => page.getByTitle(CONTROLS, { exact: true });
/** What the chip says: the model, and its effort where it has one. */
const named = (page: Page) => chip(page).locator('.mdl');
const level = (page: Page) => chip(page).locator('.lvl');

/** Opens a draft that knows no model, lets him type and pick, and then lists the models. */
async function modelsArrive(page: Page, listModels: () => unknown) {
  await botRow(page, 'Orbit').click();
  await expect(page.getByRole('main').getByRole('heading', { level: 1 })).toHaveText('Orbit');
  await page.keyboard.press('Alt+n');
  // No model is named, so there are no levels to offer.
  await expect(named(page)).toHaveText('Model');
  await expect(level(page)).toHaveCount(0);
  await field(page).fill('half a thought');

  await listModels();

  await expect(named(page)).toHaveText('Opus 5.6');
  await expect(level(page)).toHaveText('High');
  // What he picks then stays, over what the core offers for the draft.
  await page.keyboard.press('Control+Shift+M');
  const picker = page.getByRole('dialog', { name: CONTROLS, exact: true });
  await picker.getByRole('option').filter({ hasText: 'Fable 5.2' }).click();
  await page.keyboard.press('Escape');
  await expect(named(page)).toHaveText('Fable 5.2');
  await expect(level(page)).toHaveText('X-high');
  await listModels();
  await expect(named(page)).toHaveText('Fable 5.2');
  await expect(level(page)).toHaveText('X-high');
  await expect(field(page)).toHaveValue('half a thought');
  await expect(page.getByRole('main').locator('.say')).toHaveText(
    'Start a session with Orbit in no project.',
  );
}

test('a draft learns the models that are listed after it opened', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  let unlisted = true;
  let roster = '';
  let listModels = () => {};
  await page.routeWebSocket(/^ws:/, (socket) => {
    const server = socket.connectToServer();
    const drafts = new Set<number>();
    socket.onMessage((sent) => {
      const call = JSON.parse(String(sent)) as { id: number; method: string };
      if (call.method === 'draft') drafts.add(call.id);
      server.send(sent);
    });
    server.onMessage((received) => {
      const message = JSON.parse(String(received));
      if (message.event === 'roster') roster = String(received);
      if (unlisted && drafts.has(message.id)) {
        Object.assign(message.result.composer, { modelId: '', modelName: '' });
      }
      socket.send(JSON.stringify(message));
    });
    listModels = () => {
      unlisted = false;
      socket.send(roster);
    };
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await modelsArrive(page, () => listModels());
});

test('inside the app a draft learns them too', async ({ page, site, core, problems }) => {
  void problems;
  await installTauri(page, { bridge: core, token: 'any', keychain: true, modelsLater: true });
  await page.goto(site);
  await page.getByRole('button', { name: 'Try the demo' }).click();
  await modelsArrive(page, () => page.evaluate('window.listModels()'));
});
