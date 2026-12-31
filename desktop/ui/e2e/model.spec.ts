// The composer's one chip and its drop-down: the models, the effort and the approvals (the last in
// approvals.spec.ts). On the fixture he keeps Fable 5.2 (which remembers X-high), Opus 5.6 and
// GPT-6.2 Sol (nine levels), GPT-5.6 Tera (two) and Gemma 4 27B (none). Not Sonnet 5.6.
import type { Locator, Page } from '@playwright/test';
import type { ModelList } from '../src/core/types';
import { botRow, expect, startCore, test } from './harness';

const CONTROLS = 'Model, effort and approvals';
const chip = (app: Page) => app.getByTitle(CONTROLS, { exact: true });
const picker = (app: Page) => app.getByRole('dialog', { name: CONTROLS, exact: true });
const search = (app: Page) => picker(app).getByRole('textbox');
const rows = (app: Page) => picker(app).getByRole('option');
const row = (app: Page, name: string) =>
  rows(app).filter({ has: app.getByText(name, { exact: true }) });
const groups = (app: Page) => picker(app).locator('.pm-h');
const efforts = (app: Page) => picker(app).getByRole('radiogroup', { name: 'Effort' });
const levels = (app: Page) => efforts(app).getByRole('radio');
const level = (app: Page, name: string) => efforts(app).getByRole('radio', { name, exact: true });
const inUse = (app: Page) => efforts(app).getByRole('radio', { checked: true });
const approval = (app: Page) =>
  picker(app).getByRole('radiogroup', { name: /^Approvals/ }).getByRole('radio', { checked: true });
const box = (app: Page, name: string) =>
  picker(app).getByRole('checkbox', { name, exact: true });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const title = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });
const why = (app: Page) => app.locator('.composer').getByRole('status');
/** The same lines in the drop-down, which covers them. A screen reader has them from the composer. */
const covered = (app: Page) => picker(app).locator('.pm-notes p');

const KEPT = ['Fable 5.2X-high', 'Opus 5.6', 'GPT-6.2 Sol', 'GPT-5.6 Tera', 'Gemma 4 27B'];
const NINE = ['Off', 'Minimal', 'Low', 'Medium', 'High', 'X-high', 'Max', 'Ultra', 'Persistent'];

/** What the chip says. With no `effort` it names the model alone. */
async function chipSays(app: Page, model: string, effort?: string) {
  await expect(chip(app).locator('.mdl')).toHaveText(model);
  if (effort) await expect(chip(app).locator('.lvl')).toHaveText(effort);
  else await expect(chip(app).locator('.lvl')).toHaveCount(0);
}

async function orbit(app: Page) {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
}

async function openPicker(app: Page) {
  await chip(app).click();
  await expect(search(app)).toBeFocused();
  await expect(rows(app).first()).toBeVisible();
}

/** Esc closes the drop-down: in "Edit list" it first goes back. */
async function close(app: Page) {
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
}

async function take(app: Page, model: string) {
  await openPicker(app);
  await row(app, model).click();
  await close(app);
}

async function takeLevel(app: Page, name: string) {
  await openPicker(app);
  await level(app, name).click();
  await close(app);
}

/** A press of the mouse where `target` is, also when a popover lies over it. */
async function pressOn(app: Page, target: Locator) {
  const { x, y, width, height } = (await target.boundingBox())!;
  await app.mouse.click(x + width / 2, y + height / 2);
}

test('one chip names the model and its effort, and ⇧⌘M opens and closes the drop-down', async ({
  app,
}) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await expect(chip(app)).toHaveAccessibleName('Model Opus 5.6, effort Medium, approvals Smart');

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
});

test('↓ and ↵ take a model, and the drop-down stays with the levels of that model', async ({
  app,
}) => {
  await orbit(app);
  await app.keyboard.press('Control+Shift+M');
  await expect(rows(app).first()).toBeVisible();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');

  // It has Low and High, and the chat was on Medium.
  await expect(row(app, 'GPT-5.6 Tera')).toHaveAttribute('aria-selected', 'true');
  await expect(levels(app)).toHaveText(['Low', 'High']);
  await expect(inUse(app)).toHaveText('Low');
  await expect(search(app)).toBeFocused();
  await chipSays(app, 'GPT-5.6 Tera', 'Low');
  await close(app);
  await expect(field(app)).toBeFocused();
});

test('a press on a model uses it with the effort that it remembers', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await row(app, 'Fable 5.2').click();

  await expect(inUse(app)).toHaveText('X-high');
  await expect(search(app)).toBeFocused();
  await chipSays(app, 'Fable 5.2', 'X-high');
});

test('a model with no levels has no effort part, and ⇧⌘E does nothing', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await row(app, 'Gemma 4 27B').click();
  await expect(efforts(app)).toHaveCount(0);
  await chipSays(app, 'Gemma 4 27B');
  await close(app);

  await app.keyboard.press('Control+Shift+E');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('⇧⌘E opens on the level in use, among the nine that the model has', async ({ app }) => {
  await orbit(app);
  // The key has a part to open once the list has said the model's levels.
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+E');

  await expect(levels(app)).toHaveText(NINE);
  await expect(inUse(app)).toHaveText('Medium');
  await expect(level(app, 'Medium')).toBeFocused();

  await app.keyboard.press('Control+Shift+E');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('a key moves to its part of the open drop-down, and closes it from there', async ({ app }) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+M');
  await expect(search(app)).toBeFocused();

  await app.keyboard.press('Control+Shift+E');
  await expect(level(app, 'Medium')).toBeFocused();
  await app.keyboard.press('Control+Shift+A');
  await expect(approval(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+M');
  await expect(search(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+A');
  await app.keyboard.press('Control+Shift+A');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('Tab goes from part to part and stays in the drop-down', async ({ app }) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await openPicker(app);
  const edit = picker(app).getByRole('button', { name: 'Edit list' });
  const parts = [level(app, 'Medium'), approval(app), edit, search(app)];

  for (const part of parts) {
    await app.keyboard.press('Tab');
    await expect(part).toBeFocused();
  }
  await app.keyboard.press('Shift+Tab');
  await expect(edit).toBeFocused();
});

test('← → move over the levels, ↵ or Space takes one and Esc takes none', async ({ app }) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+E');
  await expect(level(app, 'Medium')).toBeFocused();
  await app.keyboard.press('ArrowRight');
  await app.keyboard.press('ArrowRight');
  await app.keyboard.press('ArrowLeft');
  await expect(level(app, 'High')).toBeFocused();
  // Nothing is taken before ↵.
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Enter');
  await chipSays(app, 'Opus 5.6', 'High');
  await expect(level(app, 'High')).toBeFocused();
  await app.keyboard.press('ArrowRight');
  await app.keyboard.press('Space');
  await chipSays(app, 'Opus 5.6', 'X-high');

  await app.keyboard.press('ArrowRight');
  await close(app);
  await expect(field(app)).toBeFocused();
  await chipSays(app, 'Opus 5.6', 'X-high');
});

test('a level that he takes is on the chip and on the row of its model', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await level(app, 'Low').click();
  await chipSays(app, 'Opus 5.6', 'Low');
  await expect(row(app, 'Opus 5.6')).toHaveText('Opus 5.6Low');

  await row(app, 'Fable 5.2').click();
  await chipSays(app, 'Fable 5.2', 'X-high');
  await row(app, 'Opus 5.6').click();
  await chipSays(app, 'Opus 5.6', 'Low');
});

test('a press outside the drop-down only closes it', async ({ app }) => {
  await orbit(app);

  for (const under of [botRow(app, 'Juno'), chip(app)]) {
    await chip(app).click();
    await expect(picker(app)).toBeVisible();
    await pressOn(app, under);
    await expect(app.getByRole('dialog')).toHaveCount(0);
    await expect(field(app)).toBeFocused();
    await expect(title(app)).toHaveText('Orbit');
  }
});

test('Esc closes the drop-down and sends nothing', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await app.keyboard.press('ArrowDown');
  await close(app);

  await expect(field(app)).toBeFocused();
  await chipSays(app, 'Opus 5.6', 'Medium');
});

test('search finds a model that he does not keep, to use it once', async ({ app }) => {
  await orbit(app);
  await openPicker(app);
  await app.keyboard.type('son');
  await expect(rows(app)).toHaveText(['Sonnet 5.6Anthropic']);
  await expect(groups(app)).toHaveCount(0);
  await app.keyboard.press('Enter');
  // It remembers no level: the chat keeps its own.
  await chipSays(app, 'Sonnet 5.6', 'Medium');
  await close(app);

  await openPicker(app);
  await expect(row(app, 'Sonnet 5.6')).toHaveCount(1);
  await row(app, 'Opus 5.6').click();
  await chipSays(app, 'Opus 5.6', 'Medium');
  await expect(rows(app)).toHaveCount(KEPT.length);
  await app.keyboard.type('zzz');
  await expect(picker(app).getByText('No model matches.')).toBeVisible();
});

test('Edit list and Done pressed with the keyboard leave the keys working', async ({ app }) => {
  await orbit(app);
  await openPicker(app);

  await app.keyboard.press('Shift+Tab');
  await expect(picker(app).getByRole('button', { name: 'Edit list' })).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(search(app)).toBeFocused();
  await expect(box(app, 'Fable 5.2')).toBeChecked();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');
  await expect(box(app, 'Fable 5.2')).not.toBeChecked();

  await app.keyboard.press('Shift+Tab');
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
  await takeLevel(app, 'Low');
  await openPicker(app);
  await picker(app).getByRole('button', { name: 'Edit list' }).click();

  await expect(box(app, 'Gemma 4 27B')).toBeChecked();
  await expect(box(app, 'Sonnet 5.6')).not.toBeChecked();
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

test('a draft carries its model and its effort into the new session', async ({ app }) => {
  await orbit(app);
  await app.keyboard.press('Alt+n');
  await expect(title(app)).toHaveText('New session');
  await take(app, 'Fable 5.2');
  await chipSays(app, 'Fable 5.2', 'X-high');

  await openPicker(app);
  await app.keyboard.type('son');
  await row(app, 'Sonnet 5.6').click();
  await chipSays(app, 'Sonnet 5.6', 'High');
  await close(app);
  // He does not keep it, and it is the one in use.
  await openPicker(app);
  await expect(row(app, 'Sonnet 5.6')).toHaveAttribute('aria-selected', 'true');
  await expect(rows(app)).toHaveCount(KEPT.length + 1);
  await level(app, 'Max').click();
  await chipSays(app, 'Sonnet 5.6', 'Max');
  // A press on the model in use keeps what he chose.
  await expect(row(app, 'Sonnet 5.6')).toHaveText('Sonnet 5.6Max');
  await row(app, 'Sonnet 5.6').click();
  await chipSays(app, 'Sonnet 5.6', 'Max');
  await close(app);

  await field(app).fill('Count the open issues');
  await field(app).press('Enter');
  await expect(title(app)).toHaveText('Count the open issues');
  await chipSays(app, 'Sonnet 5.6', 'Max');
});

test('a draft shows its own level on the model in use, not the remembered one', async ({
  app,
}) => {
  await orbit(app);
  await app.keyboard.press('Alt+n');
  await expect(title(app)).toHaveText('New session');
  await take(app, 'Fable 5.2');
  await takeLevel(app, 'Low');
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
    // The drop-down covers the composer's line: it shows it too.
    await expect(covered(app)).toHaveText(said);
    await close(app);
    await expect(why(app)).toHaveText(said);
  };
  await orbit(app);

  await refused();
  await chipSays(app, 'Opus 5.6', 'Medium');
  await expect(app.locator('.toast')).toHaveCount(0);
  // Opening the drop-down is no choice.
  await openPicker(app);
  await expect(why(app)).toHaveText(said);
  await level(app, 'Low').click();
  await expect(why(app)).toHaveCount(0);
  await expect(covered(app)).toHaveCount(0);
  await close(app);

  await refused();
  await field(app).fill('Count the open issues');
  await field(app).press('Enter');
  await expect(why(app)).toHaveCount(0);
});

/** Opens a session through the finder. */
async function find(app: Page, name: string) {
  await app.keyboard.press('Control+k');
  await app.keyboard.type(name);
  await app.keyboard.press('Enter');
  await expect(title(app)).toContainText(name);
}

test('the gateway’s question on a model is said in its words, and “Use it” takes the model', async ({
  app,
}) => {
  await find(app, 'Rootless Docker migration');
  await expect(why(app)).toContainText(
    'GPT-6.2 Sol costs more than most models.\nUse it only if you mean to.',
    { useInnerText: true },
  );
  await chipSays(app, 'Opus 5.6', 'High');

  const yes = app.locator('.composer').getByRole('button', { name: 'Use it' });
  await field(app).press('Shift+Tab');
  await expect(yes).toBeFocused();
  await app.keyboard.press('Enter');

  await chipSays(app, 'GPT-6.2 Sol', 'High');
  await expect(why(app)).toHaveCount(0);
  await expect(field(app)).toBeFocused();
});

test('the question is also in the drop-down, where ⇧⇥ reaches “Use it”', async ({ app }) => {
  await find(app, 'Rootless Docker migration');
  await chipSays(app, 'Opus 5.6', 'High');
  await openPicker(app);
  await expect(covered(app)).toContainText('GPT-6.2 Sol costs more than most models.');

  const yes = picker(app).getByRole('button', { name: 'Use it' });
  await expect(search(app)).toBeFocused();
  await app.keyboard.press('Shift+Tab');
  await expect(yes).toBeFocused();
  await app.keyboard.press('Enter');

  await chipSays(app, 'GPT-6.2 Sol', 'High');
  await expect(covered(app)).toHaveCount(0);
  await expect(search(app)).toBeFocused();
});

test('a turn that another model took is said, and picking the held model keeps the line', async ({
  app,
}) => {
  const said = 'GPT-6.2 Sol could not respond (authentication failed). Opus 5.6 answered.';
  await find(app, 'Disk usage report');
  await expect(why(app)).toHaveText(said);
  await chipSays(app, 'Opus 5.6', 'High');

  await openPicker(app);
  await expect(covered(app)).toHaveText(said);
  await row(app, 'GPT-6.2 Sol').click();
  await expect(why(app)).toHaveText(said);
  await chipSays(app, 'Opus 5.6', 'High');

  await row(app, 'Fable 5.2').click();
  await expect(why(app)).toHaveCount(0);
});

/** A page whose core answers one method with what the test says, in place of the core. */
async function answering(
  page: Page,
  site: string,
  core: string,
  answer: (method: string) => object | 'hold' | undefined,
) {
  await page.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    socket.onMessage((sent) => {
      const call = JSON.parse(String(sent)) as { id: number; method: string };
      const given = answer(call.method);
      if (given === 'hold') return;
      if (given) socket.send(JSON.stringify({ id: call.id, ...given }));
      else server.send(sent);
    });
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await orbit(page);
}

for (const [refused, choose, reason] of [
  ['setModel', (page: Page) => take(page, 'Fable 5.2'), 'The gateway has no such model'],
  ['setEffort', (page: Page) => takeLevel(page, 'Low'), 'Opus 5.6 does not offer low effort'],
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
    await choose(page);

    await expect(why(page)).toHaveText(reason);
    await chipSays(page, 'Opus 5.6', 'Medium');
    await expect(page.locator('.toast')).toHaveCount(0);
    await openPicker(page);
    await expect(why(page)).toHaveCount(0);
  });
}

test('the drop-down has one size, with their list, without one and while it loads', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  let mode: 'normal' | 'empty' | 'loading' = 'normal';
  await answering(page, site, core, (method) => {
    if (method !== 'models' || mode === 'normal') return undefined;
    if (mode === 'loading') return 'hold';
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

  mode = 'loading';
  await chip(page).click();
  await expect(picker(page)).toBeVisible();
  await expect.poll(size).toEqual({ width: 340, height: 420 });
  await page.keyboard.press('Escape');

  mode = 'empty';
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
