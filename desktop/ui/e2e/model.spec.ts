// The model chip and its popover. On the fixture he keeps Fable 5.2 (which remembers X-high),
// Opus 5.6, GPT-6.2 Sol, GPT-5.6 Tera (two levels) and Gemma 4 27B (none). Not Sonnet 5.6.
import type { Page } from '@playwright/test';
import type { ModelList } from '../src/core/types';
import { botRow, expect, startCore, test } from './harness';

const chip = (app: Page) => app.getByTitle('Model and effort');
const picker = (app: Page) => app.getByRole('dialog', { name: 'Model and effort' });
const search = (app: Page) => picker(app).getByRole('textbox');
const rows = (app: Page) => picker(app).getByRole('option');
const row = (app: Page, name: string) =>
  rows(app).filter({ has: app.getByText(name, { exact: true }) });
const groups = (app: Page) => picker(app).locator('.pm-h');
const strip = (app: Page) => picker(app).getByRole('group', { name: 'Effort' });
const level = (app: Page, name: string) => strip(app).getByRole('button', { name, exact: true });
const pressed = (app: Page) => strip(app).locator('[aria-pressed="true"]');
const stripOf = (app: Page) => picker(app).locator('.pm-effort-h');
const box = (app: Page, name: string) =>
  picker(app).getByRole('checkbox', { name, exact: true });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const title = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });
const why = (app: Page) => app.locator('.composer').getByRole('status');

const KEPT = ['Fable 5.2X-high', 'Opus 5.6', 'GPT-6.2 Sol', 'GPT-5.6 Tera', 'Gemma 4 27B'];

async function orbit(app: Page) {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
}

async function openPicker(app: Page) {
  await chip(app).click();
  await expect(search(app)).toBeFocused();
  await expect(rows(app).first()).toBeVisible();
}

test('the chip names the model and its effort, and ⇧⌘M opens and closes its popover', async ({
  app,
}) => {
  await orbit(app);
  await expect(chip(app)).toHaveText('Opus 5.6 · Medium');

  await app.keyboard.press('Control+Shift+M');
  await expect(search(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+M');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('the short list holds the models that he keeps and the one in use', async ({ app }) => {
  await orbit(app);
  await openPicker(app);

  await expect(groups(app)).toHaveText(['Anthropic', 'OpenAI', 'OpenRouter']);
  await expect(rows(app)).toHaveText(KEPT);
  await expect(row(app, 'Opus 5.6')).toHaveAttribute('aria-selected', 'true');
  await expect(stripOf(app)).toContainText('Effort · Opus 5.6');
  await expect(pressed(app)).toHaveText('Medium');
});

test('the strip has the levels of the model that has the focus', async ({ app }) => {
  await orbit(app);
  await openPicker(app);

  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('ArrowDown');
  await expect(stripOf(app)).toContainText('Effort · GPT-5.6 Tera');
  await expect(strip(app).getByRole('button')).toHaveText(['Low', 'High']);

  await app.keyboard.press('ArrowDown');
  await expect(picker(app).getByText('Gemma 4 27B has no effort levels.')).toBeVisible();
  await expect(strip(app)).toHaveCount(0);
});

test('a press on a model uses it with the effort that it remembers', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await row(app, 'Fable 5.2').click();

  await expect(picker(app)).toBeHidden();
  await expect(chip(app)).toHaveText('Fable 5.2 · X-high');
  await expect(field(app)).toBeFocused();
});

test('a model with no effort setting shows only its name', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await row(app, 'Gemma 4 27B').click();
  await expect(chip(app)).toHaveText('Gemma 4 27B');
});

test('a press on a level is remembered for that model', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await level(app, 'Low').click();
  await expect(picker(app)).toBeHidden();
  await expect(chip(app)).toHaveText('Opus 5.6 · Low');

  await openPicker(app);
  await expect(row(app, 'Opus 5.6')).toHaveText('Opus 5.6Low');
  await row(app, 'Fable 5.2').click();
  await expect(chip(app)).toHaveText('Fable 5.2 · X-high');
  await openPicker(app);
  await row(app, 'Opus 5.6').click();
  await expect(chip(app)).toHaveText('Opus 5.6 · Low');
});

test('a level of the strip uses the model that the strip stands for', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await app.keyboard.press('ArrowDown');
  await level(app, 'Medium').click();
  await expect(chip(app)).toHaveText('GPT-6.2 Sol · Medium');
});

test('the keys move through the rows and the levels, and nothing is sent before ↵', async ({
  app,
}) => {
  await orbit(app);
  await openPicker(app);

  await app.keyboard.press('ArrowDown');
  await expect(stripOf(app)).toContainText('Effort · GPT-6.2 Sol');
  await expect(pressed(app)).toHaveText('High');
  await app.keyboard.press('ArrowLeft');
  await expect(pressed(app)).toHaveText('Medium');
  await app.keyboard.press('ArrowRight');
  await app.keyboard.press('ArrowRight');
  await expect(pressed(app)).toHaveText('X-high');
  await expect(chip(app)).toHaveText('Opus 5.6 · Medium');
  await expect(row(app, 'GPT-6.2 Sol')).toHaveText('GPT-6.2 Sol');

  await app.keyboard.press('Enter');
  await expect(picker(app)).toBeHidden();
  await expect(chip(app)).toHaveText('GPT-6.2 Sol · X-high');

  await openPicker(app);
  await app.keyboard.press('ArrowUp');
  await expect(stripOf(app)).toContainText('Effort · Opus 5.6');
});

test('↵ on a model that remembers no effort uses the level that is shown', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await level(app, 'Low').click();
  await openPicker(app);
  await app.keyboard.press('ArrowDown');
  await expect(pressed(app)).toHaveText('High');
  await app.keyboard.press('Enter');
  await expect(chip(app)).toHaveText('GPT-6.2 Sol · High');
});

test('Esc closes and sends nothing', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('ArrowLeft');
  await app.keyboard.press('Escape');

  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
  await expect(chip(app)).toHaveText('Opus 5.6 · Medium');
  await openPicker(app);
  await app.keyboard.press('ArrowDown');
  await expect(pressed(app)).toHaveText('High');
});

test('with text in the search field ← → belong to the field', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await app.keyboard.type('opus 5.6');
  await expect(rows(app)).toHaveCount(1);
  await app.keyboard.press('ArrowLeft');
  await app.keyboard.press('ArrowLeft');
  await expect(pressed(app)).toHaveText('Medium');
  await app.keyboard.type('x');
  await expect(search(app)).toHaveValue('opus 5x.6');
});

test('search finds a model that he does not keep, to use it once', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await app.keyboard.type('son');
  await expect(rows(app)).toHaveText(['Sonnet 5.6Anthropic']);
  await expect(groups(app)).toHaveCount(0);
  await expect(stripOf(app)).toContainText('Effort · Sonnet 5.6');
  await app.keyboard.press('Enter');
  await expect(chip(app)).toHaveText('Sonnet 5.6 · High');

  await openPicker(app);
  await expect(row(app, 'Sonnet 5.6')).toHaveCount(1);
  await row(app, 'Opus 5.6').click();
  await expect(chip(app)).toHaveText('Opus 5.6 · High');
  await openPicker(app);
  await expect(rows(app)).toHaveCount(KEPT.length);
  await app.keyboard.type('zzz');
  await expect(picker(app).getByText('No model matches.')).toBeVisible();
});

test('Edit list and Done pressed with the keyboard leave the keys working', async ({ app }) => {
  await orbit(app);
  await openPicker(app);

  await app.keyboard.press('Tab');
  await expect(picker(app).getByRole('button', { name: 'Edit list' })).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(search(app)).toBeFocused();
  await expect(box(app, 'Fable 5.2')).toBeChecked();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');
  await expect(box(app, 'Fable 5.2')).not.toBeChecked();

  await app.keyboard.press('Tab');
  await app.keyboard.press('Enter');
  await expect(search(app)).toBeFocused();
  await expect(rows(app).first()).toHaveText('Opus 5.6');
});

test('Edit list takes a model off the short list, also after a reload', async ({
  app,
  page,
  site,
}) => {
  await orbit(app);
  await openPicker(app);
  await level(app, 'Low').click();
  await openPicker(app);
  await picker(app).getByRole('button', { name: 'Edit list' }).click();

  await expect(box(app, 'Gemma 4 27B')).toBeChecked();
  await expect(box(app, 'Sonnet 5.6')).not.toBeChecked();
  await expect(strip(app)).toHaveCount(0);
  await box(app, 'Gemma 4 27B').click();
  await expect(box(app, 'Gemma 4 27B')).not.toBeChecked();
  await expect(search(app)).toBeFocused();
  await picker(app).getByRole('button', { name: 'Done' }).click();
  await expect(row(app, 'Fable 5.2')).toBeVisible();
  await expect(row(app, 'Gemma 4 27B')).toHaveCount(0);

  // A core that knows nothing of it: what the page stored tells it.
  const fresh = await startCore();
  try {
    await page.goto(`${site}/?bridge=${encodeURIComponent(fresh.address)}`);
    await orbit(app);
    await openPicker(app);
    await expect(rows(app)).toHaveText(['Fable 5.2X-high', 'Opus 5.6Low', ...KEPT.slice(2, 4)]);
  } finally {
    await fresh.stop();
  }
});

test('in Edit list the search narrows the whole list, ↵ checks and Esc goes back', async ({
  app,
}) => {
  await orbit(app);
  await openPicker(app);
  await picker(app).getByRole('button', { name: 'Edit list' }).click();
  await app.keyboard.type('sonnet');
  await expect(picker(app).getByRole('checkbox')).toHaveCount(1);
  await app.keyboard.press('Enter');
  await expect(box(app, 'Sonnet 5.6')).toBeChecked();

  await app.keyboard.press('Escape');
  await expect(search(app)).toHaveValue('');
  await expect(row(app, 'Sonnet 5.6')).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
});

test('a draft carries its model and effort into the new session', async ({ app }) => {
  await orbit(app);
  await app.keyboard.press('Alt+n');
  await expect(title(app)).toHaveText('New session');
  await openPicker(app);
  await row(app, 'Fable 5.2').click();
  await expect(chip(app)).toHaveText('Fable 5.2 · X-high');

  await openPicker(app);
  await app.keyboard.type('son');
  await row(app, 'Sonnet 5.6').click();
  await expect(chip(app)).toHaveText('Sonnet 5.6 · High');
  // He does not keep it, and it is the one in use.
  await openPicker(app);
  await expect(row(app, 'Sonnet 5.6')).toHaveAttribute('aria-selected', 'true');
  await expect(rows(app)).toHaveCount(KEPT.length + 1);
  await level(app, 'Max').click();
  await expect(chip(app)).toHaveText('Sonnet 5.6 · Max');
  // A press on the model in use keeps what he chose.
  await openPicker(app);
  await expect(row(app, 'Sonnet 5.6')).toHaveText('Sonnet 5.6Max');
  await row(app, 'Sonnet 5.6').click();
  await expect(chip(app)).toHaveText('Sonnet 5.6 · Max');

  await field(app).fill('Count the open issues');
  await field(app).press('Enter');
  await expect(title(app)).toHaveText('Count the open issues');
  await expect(chip(app)).toHaveText('Sonnet 5.6 · Max');
});

test('a draft shows its own level on the model in use, not the remembered one', async ({
  app,
}) => {
  await orbit(app);
  await app.keyboard.press('Alt+n');
  await expect(title(app)).toHaveText('New session');
  await openPicker(app);
  await row(app, 'Fable 5.2').click();
  await openPicker(app);
  await level(app, 'Low').click();
  await openPicker(app);
  await expect(row(app, 'Fable 5.2')).toHaveText('Fable 5.2Low');
});

test('a model that is refused is said with the reason, until his next choice or message', async ({
  app,
}) => {
  const said = 'The gateway refused the model Nova Lite 2: model_unavailable.';
  const refused = async () => {
    await openPicker(app);
    await app.keyboard.type('nova lite');
    await row(app, 'Nova Lite 2').click();
    await expect(why(app)).toHaveText(said);
  };
  await orbit(app);

  await refused();
  await expect(chip(app)).toHaveText('Opus 5.6 · Medium');
  await expect(app.locator('.toast')).toHaveCount(0);
  // Opening the popover is no choice.
  await openPicker(app);
  await expect(why(app)).toHaveText(said);
  await level(app, 'Low').click();
  await expect(why(app)).toHaveCount(0);

  await refused();
  await field(app).fill('Count the open issues');
  await field(app).press('Enter');
  await expect(why(app)).toHaveCount(0);
});

/** A page whose core answers one method with what the test says, in place of the core. */
async function answering(
  page: Page,
  site: string,
  core: string,
  answer: (method: string) => object | undefined,
) {
  await page.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    socket.onMessage((sent) => {
      const call = JSON.parse(String(sent)) as { id: number; method: string };
      const given = answer(call.method);
      if (given) socket.send(JSON.stringify({ id: call.id, ...given }));
      else server.send(sent);
    });
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await orbit(page);
}

for (const [refused, choose, reason] of [
  ['setModel', (page: Page) => row(page, 'Fable 5.2').click(), 'The gateway has no such model'],
  ['setEffort', (page: Page) => level(page, 'Low').click(), 'Opus 5.6 does not offer low effort'],
] as const) {
  test(`a refused ${refused} leaves the chip and says why`, async ({
    page,
    site,
    core,
    problems,
  }) => {
    void problems;
    await answering(page, site, core, (method) =>
      method === refused ? { error: { type: 'refused', reason } } : undefined,
    );
    await openPicker(page);
    await choose(page);

    await expect(why(page)).toHaveText(reason);
    await expect(chip(page)).toHaveText('Opus 5.6 · Medium');
    await expect(page.locator('.toast')).toHaveCount(0);
    await chip(page).click();
    await expect(why(page)).toHaveCount(0);
  });
}

test('the popover has one size, with its list, without one and while it loads', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  let hold = false;
  await answering(page, site, core, (method) => {
    if (method !== 'models' || !hold) return undefined;
    // An empty list: he keeps none.
    return { result: { groups: [], matches: [], efforts: [] } };
  });
  await openPicker(page);
  const size = async () => {
    const { width, height } = (await picker(page).boundingBox())!;
    return { width: Math.round(width), height: Math.round(height) };
  };
  await expect.poll(size).toEqual({ width: 340, height: 420 });
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect.poll(size).toEqual({ width: 340, height: 420 });
  await page.keyboard.press('Escape');

  hold = true;
  await chip(page).click();
  await expect(picker(page).getByText('No model in the list.')).toBeVisible();
  await expect(picker(page).getByRole('button', { name: 'Edit list' })).toBeVisible();
  await expect.poll(size).toEqual({ width: 340, height: 420 });
});

const BORROWED = 'Only of Juno';

interface ListCall {
  id: number;
  method: string;
  params?: { botId?: string; conversationId?: string };
}

test('the picker of one bot does not list what only another bot has', async ({ app, core }) => {
  // The fixture offers every model to every bot. This stands in for a gateway where Juno has one of
  // its own: the list of Juno, and the list of every bot, have it.
  await app.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    const withIt = new Set<number>();
    socket.onMessage((message) => {
      const { id, method, params } = JSON.parse(String(message)) as ListCall;
      const { botId, conversationId } = params ?? {};
      const juno = botId === 'juno' || conversationId === 'c_juno';
      if (method === 'models' && (juno || (!botId && !conversationId))) withIt.add(id);
      server.send(message);
    });
    server.onMessage((message) => {
      const answer = JSON.parse(String(message)) as { id: number; result: ModelList };
      if (withIt.has(answer.id)) {
        const [group] = answer.result.groups;
        group!.models.push({ ...group!.models[0]!, id: 'own-of-juno', name: BORROWED });
      }
      socket.send(JSON.stringify(answer));
    });
  });
  await app.reload();
  const options = picker(app).getByRole('option');
  const borrowed = options.filter({ hasText: BORROWED });

  await botRow(app, 'Juno').click();
  await chip(app).click();
  await expect(borrowed).toHaveCount(1);
  await app.keyboard.press('Escape');

  await orbit(app);
  await chip(app).click();
  await expect(options.first()).toBeVisible();
  await expect(borrowed).toHaveCount(0);
  await app.keyboard.press('Escape');

  // A draft has no conversation yet: its bot says whose list it is.
  await app.keyboard.press('Alt+n');
  await expect(app.getByRole('main').locator('.say')).toContainText('Orbit');
  await chip(app).click();
  await expect(options.first()).toBeVisible();
  await expect(borrowed).toHaveCount(0);
});
