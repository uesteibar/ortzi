// The composer's one chip and its drop-down: the card with the effort, and the models (the approvals
// are in approvals.spec.ts). On the fixture he keeps Fable 5.2 (which remembers X-high), Opus 5.6 and
// GPT-6.2 Sol (nine levels), GPT-5.6 Tera (two) and Gemma 4 27B (none). Not Sonnet 5.6.
import type { Locator, Page } from '@playwright/test';
import type { Effort, ModelList } from '../src/core/types';
import { botRow, expect, startCore, test } from './harness';

const CONTROLS = 'Model, effort and approvals';
const chip = (app: Page) => app.getByTitle(CONTROLS, { exact: true });
const picker = (app: Page) => app.getByRole('dialog', { name: CONTROLS, exact: true });
const search = (app: Page) => picker(app).getByRole('textbox');
const rows = (app: Page) => picker(app).getByRole('option');
const row = (app: Page, name: string) =>
  rows(app).filter({ has: app.getByText(name, { exact: true }) });
const groups = (app: Page) => picker(app).locator('.pm-h');
const slider = (app: Page) => picker(app).getByRole('slider', { name: 'Effort' });
/** The level in large type. */
const level = (app: Page) => picker(app).locator('.cc-level');
const stops = (app: Page) => slider(app).locator('i');
/** The model's name on the card, which opens the models. */
const model = (app: Page) => picker(app).locator('.cc-model');
const approvals = (app: Page) => picker(app).getByRole('button', { name: /^Approvals/ });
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

/** With the mouse: the chip, and the model's name on the card. */
async function openModels(app: Page) {
  if (!(await picker(app).isVisible())) await chip(app).click();
  await model(app).click();
  await expect(search(app)).toBeFocused();
  await expect(rows(app).first()).toBeVisible();
}

/** Esc on the card closes the drop-down. */
async function close(app: Page) {
  await expect(model(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
}

async function take(app: Page, name: string) {
  await openModels(app);
  await row(app, name).click();
  await close(app);
}

/** Where the stop of a level is, on a model with all nine. */
async function stopOf(app: Page, name: string) {
  await expect(stops(app)).toHaveCount(NINE.length);
  // Only looks: the slider stands still, once the drop-down has its height.
  await slider(app).click({ trial: true });
  const { x, y, width, height } = (await stops(app).nth(NINE.indexOf(name)).boundingBox())!;
  return { x: x + width / 2, y: y + height / 2 };
}

/** Presses the stop of a level on the open card. */
async function pressLevel(app: Page, name: string) {
  const { x, y } = await stopOf(app, name);
  await app.mouse.click(x, y);
  await expect(level(app)).toHaveText(name);
}

async function takeLevel(app: Page, name: string) {
  await chip(app).click();
  await pressLevel(app, name);
  await close(app);
}

/** What the page asks of the core from now on, of the methods that change the model or the effort. */
async function changes(app: Page) {
  const sent: string[] = [];
  app.on('websocket', (socket) =>
    socket.on('framesent', ({ payload }) => {
      const { method, params } = JSON.parse(String(payload));
      if (method === 'setEffort') sent.push(`effort ${params.effort}`);
      if (method === 'setModel') sent.push(`model ${params.modelId}`);
    }),
  );
  await app.reload();
  return sent;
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
  await expect(chip(app)).toHaveAccessibleName(
    'Model Opus 5.6, provider Anthropic, effort Medium, approvals Smart',
  );

  await app.keyboard.press('Control+Shift+M');
  await expect(search(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+M');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('a press on the chip opens the card on the slider, with the level, the model and the approvals', async ({
  app,
}) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await chip(app).click();

  await expect(level(app)).toHaveText('Medium');
  await expect(model(app)).toHaveText('Opus 5.6');
  await expect(slider(app)).toBeFocused();
  await expect(slider(app)).toHaveAttribute('aria-valuetext', 'Medium');
  await expect(stops(app)).toHaveCount(NINE.length);
  await expect(approvals(app)).toContainText('Smart');
});

test('the level follows the pointer, and is sent once when it lifts', async ({ app }) => {
  const sent = await changes(app);
  await orbit(app);
  await chip(app).click();
  const from = await stopOf(app, 'Medium');
  const to = await stopOf(app, 'Ultra');
  const step = (to.x - from.x) / 4;

  await app.mouse.move(from.x, from.y);
  await app.mouse.down();
  for (const [i, name] of ['High', 'X-high', 'Max', 'Ultra'].entries()) {
    // The pointer may leave the slider while it holds it.
    await app.mouse.move(from.x + step * (i + 1) + 4, from.y + 60);
    await expect(level(app)).toHaveText(name);
  }
  await chipSays(app, 'Opus 5.6', 'Medium');
  expect(sent).toEqual([]);
  await app.mouse.up();
  await chipSays(app, 'Opus 5.6', 'Ultra');
  expect(sent).toEqual(['effort ultra']);

  // Back to where it was before it lifts: nothing changed.
  await app.mouse.move(to.x, to.y);
  await app.mouse.down();
  await app.mouse.move(from.x, from.y);
  await expect(level(app)).toHaveText('Medium');
  await app.mouse.move(to.x, to.y);
  await app.mouse.up();
  await expect(level(app)).toHaveText('Ultra');
  await close(app);
  expect(sent).toEqual(['effort ultra']);
});

test('Esc in the middle of a drag closes, and takes no level', async ({ app }) => {
  const sent = await changes(app);
  await orbit(app);
  await chip(app).click();
  const { x, y } = await stopOf(app, 'Max');
  await app.mouse.move(x, y);
  await app.mouse.down();
  await expect(level(app)).toHaveText('Max');
  await close(app);
  await app.mouse.up();

  await chipSays(app, 'Opus 5.6', 'Medium');
  expect(sent).toEqual([]);
});

test('the short list holds the models that he keeps and the one in use', async ({ app }) => {
  await orbit(app);
  await openModels(app);

  await expect(groups(app)).toHaveText(['Anthropic', 'OpenAI', 'OpenRouter']);
  await expect(rows(app)).toHaveText(KEPT);
  await expect(row(app, 'Opus 5.6')).toHaveAttribute('aria-selected', 'true');
});

test('↓ and ↵ take a model, and the card shows the levels of that model', async ({
  app,
}) => {
  await orbit(app);
  await app.keyboard.press('Control+Shift+M');
  await expect(rows(app).first()).toBeVisible();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');

  // It has Low and High, and the chat was on Medium.
  await expect(model(app)).toHaveText('GPT-5.6 Tera');
  await expect(stops(app)).toHaveCount(2);
  await expect(level(app)).toHaveText('Low');
  await expect(slider(app)).toBeFocused();
  await chipSays(app, 'GPT-5.6 Tera', 'Low');
  await app.keyboard.press('ArrowRight');
  await expect(level(app)).toHaveText('High');
  await close(app);
  await expect(field(app)).toBeFocused();
  await chipSays(app, 'GPT-5.6 Tera', 'High');
});

test('a press on a model uses it with the effort that it remembers', async ({ app }) => {
  await orbit(app);
  await openModels(app);
  await row(app, 'Fable 5.2').click();

  await expect(model(app)).toHaveText('Fable 5.2');
  await expect(level(app)).toHaveText('X-high');
  await expect(slider(app)).toBeFocused();
  await chipSays(app, 'Fable 5.2', 'X-high');
});

test('a model with no levels has its name alone on the card, and ⇧⌘E does nothing', async ({
  app,
}) => {
  await orbit(app);
  await openModels(app);
  await row(app, 'Gemma 4 27B').click();
  await expect(model(app)).toHaveText('Gemma 4 27B');
  await expect(slider(app)).toHaveCount(0);
  await expect(level(app)).toHaveCount(0);
  await chipSays(app, 'Gemma 4 27B');
  // The keys stay in the drop-down when the slider goes, and go to the one that comes.
  await expect(model(app)).toBeFocused();
  await app.keyboard.press('Enter');
  await row(app, 'Opus 5.6').click();
  await expect(slider(app)).toBeFocused();
  await take(app, 'Gemma 4 27B');
  await chipSays(app, 'Gemma 4 27B');

  await app.keyboard.press('Control+Shift+E');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('⇧⌘E opens on the slider and closes from there', async ({ app }) => {
  await orbit(app);
  // The key has a part to open once the list has said the model's levels.
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+E');

  await expect(level(app)).toHaveText('Medium');
  await expect(slider(app)).toBeFocused();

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
  await expect(slider(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+A');
  await expect(approval(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+M');
  await expect(search(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+M');
  await expect(picker(app)).toBeHidden();
  await app.keyboard.press('Control+Shift+E');
  await app.keyboard.press('Control+Shift+A');
  await app.keyboard.press('Control+Shift+A');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();
});

test('Tab goes from part to part and stays in the drop-down', async ({ app }) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  /** ⇥ through all of them and round, and one back. */
  const round = async (parts: Locator[]) => {
    for (const part of [...parts, parts[0]!]) {
      await app.keyboard.press('Tab');
      await expect(part).toBeFocused();
    }
    await app.keyboard.press('Shift+Tab');
    await expect(parts.at(-1)!).toBeFocused();
  };
  const back = picker(app).getByRole('button', { name: 'Back' });
  const edit = picker(app).getByRole('button', { name: 'Edit list' });

  await chip(app).click();
  await expect(slider(app)).toBeFocused();
  await round([approvals(app), model(app), slider(app)]);
  await openModels(app);
  await round([edit, back, search(app)]);
  await app.keyboard.press('Control+Shift+A');
  await expect(approval(app)).toBeFocused();
  await round([approvals(app), approval(app)]);
});

test('Esc goes back to the card that he has seen, and closes from there', async ({ app }) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await openModels(app);
  await app.keyboard.press('Escape');
  await expect(model(app)).toBeFocused();
  await approvals(app).click();
  await expect(approval(app)).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(approvals(app)).toBeFocused();
  await close(app);
  await expect(field(app)).toBeFocused();

  // A page that its key opened closes at once, also by way of another page.
  await app.keyboard.press('Control+Shift+M');
  await expect(search(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+A');
  await expect(approval(app)).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();

  // Until he has seen the card.
  await app.keyboard.press('Control+Shift+M');
  await app.keyboard.press('Control+Shift+E');
  await app.keyboard.press('Control+Shift+M');
  await expect(search(app)).toBeFocused();
  await app.keyboard.press('Escape');
  await expect(level(app)).toBeVisible();
  await close(app);
});

test('the keys move the level, which is sent once when they rest', async ({ app }) => {
  const sent = await changes(app);
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+E');

  for (const [key, name] of [
    ['ArrowRight', 'High'],
    ['ArrowUp', 'X-high'],
    ['ArrowLeft', 'High'],
    ['ArrowDown', 'Medium'],
    ['End', 'Persistent'],
    ['ArrowRight', 'Persistent'],
    ['Home', 'Off'],
    ['ArrowRight', 'Minimal'],
  ] as const) {
    await app.keyboard.press(key);
    await expect(level(app)).toHaveText(name);
  }
  await chipSays(app, 'Opus 5.6', 'Minimal');
  expect(sent).toEqual(['effort minimal']);
  await expect(slider(app)).toBeFocused();
});

test('↵ takes the level of the keys at once and closes, and Esc does not lose it', async ({
  app,
}) => {
  const sent = await changes(app);
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  for (const [key, name] of [
    ['Enter', 'High'],
    ['Escape', 'X-high'],
  ] as const) {
    await app.keyboard.press('Control+Shift+E');
    await expect(slider(app)).toBeFocused();
    await app.keyboard.press('ArrowRight');
    await app.keyboard.press(key);
    await expect(picker(app)).toBeHidden();
    await expect(field(app)).toBeFocused();
    await chipSays(app, 'Opus 5.6', name);
  }
  // Longer than the keys rest: each was sent once.
  await app.waitForTimeout(500);
  expect(sent).toEqual(['effort high', 'effort xhigh']);
});

test('a level of the keys goes to its own model, not to the one that he takes right after', async ({
  app,
}) => {
  const sent = await changes(app);
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+E');
  await expect(slider(app)).toBeFocused();
  await app.keyboard.press('ArrowLeft');
  await app.keyboard.press('Control+Shift+M');
  // The page has changed: the level is on its way, whatever he does next.
  await expect(search(app)).toBeFocused();
  expect(sent).toEqual(['effort low']);
  await row(app, 'Fable 5.2').click();

  await chipSays(app, 'Fable 5.2', 'X-high');
  await expect(level(app)).toHaveText('X-high');
  await app.waitForTimeout(500);
  expect(sent).toEqual(['effort low', 'model anthropic/fable-5.2']);
  await openModels(app);
  await expect(row(app, 'Opus 5.6')).toHaveText('Opus 5.6Low');
});

test('a level of the keys stays with its chat when he goes to another', async ({ app }) => {
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+E');
  await expect(slider(app)).toBeFocused();
  await app.keyboard.press('ArrowLeft');
  await app.keyboard.press('Control+2');
  await expect(title(app)).not.toHaveText('Orbit');
  await expect(picker(app)).toBeHidden();
  await app.waitForTimeout(500);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Low');
});

test('a level that he takes is on the chip and on the row of its model', async ({ app }) => {
  await orbit(app);
  await chip(app).click();
  await pressLevel(app, 'Low');
  await chipSays(app, 'Opus 5.6', 'Low');
  await openModels(app);
  await expect(row(app, 'Opus 5.6')).toHaveText('Opus 5.6Low');

  await row(app, 'Fable 5.2').click();
  await chipSays(app, 'Fable 5.2', 'X-high');
  await openModels(app);
  await row(app, 'Opus 5.6').click();
  await chipSays(app, 'Opus 5.6', 'Low');
  await expect(level(app)).toHaveText('Low');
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
  const sent = await changes(app);
  await orbit(app);
  await openModels(app);
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Escape');
  await close(app);

  await expect(field(app)).toBeFocused();
  await chipSays(app, 'Opus 5.6', 'Medium');
  expect(sent).toEqual([]);
});

test('search finds a model that he does not keep, to use it once', async ({ app }) => {
  await orbit(app);
  await openModels(app);
  await app.keyboard.type('son');
  await expect(groups(app)).toHaveText(['Anthropic']);
  await expect(rows(app)).toHaveText(['Sonnet 5.6']);
  await app.keyboard.press('Enter');
  // It remembers no level: the chat keeps its own.
  await chipSays(app, 'Sonnet 5.6', 'Medium');
  await close(app);

  await openModels(app);
  await expect(row(app, 'Sonnet 5.6')).toHaveCount(1);
  await row(app, 'Opus 5.6').click();
  await chipSays(app, 'Opus 5.6', 'Medium');
  await openModels(app);
  await expect(rows(app)).toHaveCount(KEPT.length);
  await app.keyboard.type('zzz');
  await expect(picker(app).getByText('No model matches.')).toBeVisible();
});

test('search results are under their provider, with the effort that each remembers', async ({
  app,
}) => {
  await orbit(app);
  await openModels(app);
  await app.keyboard.type('fable');
  await expect(groups(app)).toHaveText(['Anthropic']);
  await expect(rows(app)).toHaveText(['Fable 5.2X-high']);

  await search(app).fill('5.6');
  await expect(groups(app)).toHaveText(['Anthropic', 'OpenAI']);
  await expect(rows(app)).toHaveText(['Opus 5.6', 'Sonnet 5.6', 'GPT-5.6 Sol', 'GPT-5.6 Tera']);
  // The first result is highlighted, and the keys go over the rows in the order on screen.
  const highlighted = picker(app).locator('.pm.sel');
  await expect(highlighted).toHaveText('Opus 5.6');
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('ArrowDown');
  await expect(highlighted).toHaveText('GPT-5.6 Sol');
  await app.keyboard.press('ArrowUp');
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');
  await chipSays(app, 'GPT-5.6 Sol', 'Medium');
});

/** Where the highlighted row is: wholly in the list, and not under its provider. */
const highlightInSight = (app: Page) =>
  picker(app)
    .locator('.pm-list')
    .evaluate((list) => {
      const row = list.querySelector('.pm.sel')!;
      const heading = row.closest('[role="group"]')!.querySelector('.pm-h')!;
      const { top, bottom } = row.getBoundingClientRect();
      const inList = bottom <= list.getBoundingClientRect().bottom + 0.5;
      return inList && top >= heading.getBoundingClientRect().bottom - 0.5;
    });

test('a provider stays in sight while its models scroll, and no row of the keys is under it', async ({
  app,
}) => {
  await orbit(app);
  await openModels(app);
  await picker(app).getByRole('button', { name: 'Edit list' }).click();
  const list = picker(app).locator('.pm-list');
  /** How far under the top of the list a provider's heading is. */
  const under = async (provider: string) => {
    const heading = groups(app).filter({ hasText: provider });
    return Math.round((await heading.boundingBox())!.y - (await list.boundingBox())!.y);
  };
  await expect(groups(app)).toHaveText(['Anthropic', 'OpenAI', 'OpenRouter', 'Homelab']);
  await box(app, 'Llama 5 405B').evaluate((row) => row.scrollIntoView({ block: 'center' }));
  await expect.poll(() => under('OpenRouter')).toBe(0);

  await search(app).fill('a');
  await expect(groups(app).first()).toHaveText('Anthropic');
  const count = await picker(app).getByRole('checkbox').count();
  expect(count).toBeGreaterThan(20);
  for (const key of ['ArrowDown', 'ArrowUp']) {
    for (let step = 1; step < count; step++) {
      await app.keyboard.press(key);
      await expect.poll(() => highlightInSight(app), `${key} ${step}`).toBe(true);
    }
  }
});

/** Names as long as real ones, which the fixture does not have. */
const LONG: Record<string, string> = {
  'Opus 5.6': 'claude-sonnet-5-6[1m]-extended-context-preview',
  'Sonnet 5.6': 'qwen/qwen3-coder-480b-a35b-instruct:free',
};

test('a long name is whole, on a second line', async ({ app, core }) => {
  await app.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    const lists = new Set<number>();
    socket.onMessage((sent) => {
      const { id, method } = JSON.parse(String(sent)) as ListCall;
      if (method === 'models') lists.add(id);
      server.send(sent);
    });
    server.onMessage((received) => {
      const message = JSON.parse(String(received)) as { id: number; result: ModelList };
      if (lists.has(message.id)) {
        for (const group of message.result.groups) {
          if (group.provider === 'Anthropic') group.provider = 'Claude Code (subscription)';
          for (const one of group.models) one.name = LONG[one.name] ?? one.name;
        }
      }
      socket.send(JSON.stringify(message));
    });
  });
  await app.reload();
  await orbit(app);
  await openModels(app);

  /** Each long name has all of itself in sight, on more than one line. */
  const whole = async (...names: string[]) => {
    for (const name of names) {
      const shown = picker(app).locator('.pmn').getByText(name, { exact: true });
      await expect(shown).toBeVisible();
      const { cut, lines } = await shown.evaluate((node) => {
        const text = document.createRange();
        text.selectNodeContents(node);
        return {
          cut: node.scrollWidth > node.clientWidth + 1,
          lines: new Set([...text.getClientRects()].map((r) => Math.round(r.top))).size,
        };
      });
      expect({ name, cut, lines }).toEqual({ name, cut: false, lines: 2 });
    }
  };
  await whole(LONG['Opus 5.6']!);
  await app.keyboard.type('n');
  await whole(LONG['Opus 5.6']!, LONG['Sonnet 5.6']!);
  await picker(app).getByRole('button', { name: 'Edit list' }).click();
  await whole(LONG['Opus 5.6']!, LONG['Sonnet 5.6']!);
});

test('Edit list and Done pressed with the keyboard leave the keys working', async ({ app }) => {
  await orbit(app);
  await app.keyboard.press('Control+Shift+M');
  await expect(rows(app).first()).toBeVisible();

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
  await openModels(app);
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
    await openModels(app);
    await expect(rows(app)).toHaveText(['Fable 5.2X-high', 'Opus 5.6Low', ...KEPT.slice(2, 4)]);
  } finally {
    await fresh.stop();
  }
});

test('in Edit list the search narrows the whole list, ↵ checks and Esc goes back', async ({
  app,
}) => {
  await orbit(app);
  await openModels(app);
  await picker(app).getByRole('button', { name: 'Edit list' }).click();
  await app.keyboard.type('sonnet');
  await expect(picker(app).getByRole('checkbox')).toHaveCount(1);
  await expect(groups(app)).toHaveText(['Anthropic']);
  // No level, and no provider on the row.
  await expect(picker(app).getByRole('checkbox')).toHaveText('Sonnet 5.6');
  await app.keyboard.press('Enter');
  await expect(box(app, 'Sonnet 5.6')).toBeChecked();

  await app.keyboard.press('Escape');
  await expect(search(app)).toHaveValue('');
  await expect(row(app, 'Sonnet 5.6')).toBeVisible();
  await app.keyboard.press('Escape');
  await close(app);
});

test('a draft carries its model and its effort into the new session', async ({ app }) => {
  await orbit(app);
  await app.keyboard.press('Alt+n');
  await expect(title(app)).toHaveText('New session');
  await take(app, 'Fable 5.2');
  await chipSays(app, 'Fable 5.2', 'X-high');

  await openModels(app);
  await app.keyboard.type('son');
  await row(app, 'Sonnet 5.6').click();
  await chipSays(app, 'Sonnet 5.6', 'High');
  // He does not keep it, and it is the one in use.
  await openModels(app);
  await expect(row(app, 'Sonnet 5.6')).toHaveAttribute('aria-selected', 'true');
  await expect(rows(app)).toHaveCount(KEPT.length + 1);
  await app.keyboard.press('Escape');
  await pressLevel(app, 'Max');
  await chipSays(app, 'Sonnet 5.6', 'Max');
  // A press on the model in use keeps what he chose.
  await openModels(app);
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
  await openModels(app);
  await expect(row(app, 'Fable 5.2')).toHaveText('Fable 5.2Low');
  await app.keyboard.type('fable');
  await expect(rows(app)).toHaveText(['Fable 5.2Low']);
});

test('a model that is refused is said with the reason, until his next choice or message', async ({
  app,
}) => {
  const said = 'The gateway refused the model Nova Lite 2: model_unavailable.';
  const refused = async () => {
    await openModels(app);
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
  await openModels(app);
  await expect(why(app)).toHaveText(said);
  await app.keyboard.press('Escape');
  await pressLevel(app, 'Low');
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

for (const [where, key, tabs] of [
  ['the card', 'E', 2],
  ['the models', 'M', 1],
] as const) {
  test(`the question is also over ${where}, where ⇧⇥ reaches “Use it”`, async ({ app }) => {
    await find(app, 'Rootless Docker migration');
    await chipSays(app, 'Opus 5.6', 'High');
    await app.keyboard.press(`Control+Shift+${key}`);
    await expect(covered(app)).toContainText('GPT-6.2 Sol costs more than most models.');
    const part = key === 'E' ? slider(app) : search(app);
    await expect(part).toBeFocused();

    const yes = picker(app).getByRole('button', { name: 'Use it' });
    for (let i = 0; i < tabs; i++) await app.keyboard.press('Shift+Tab');
    await expect(yes).toBeFocused();
    await app.keyboard.press('Enter');

    await chipSays(app, 'GPT-6.2 Sol', 'High');
    await expect(covered(app)).toHaveCount(0);
    // The button is gone, and the keys are still in the drop-down.
    await expect(part).toBeFocused();
  });
}

test('a turn that another model took is said, and picking the held model keeps the line', async ({
  app,
}) => {
  const said = 'GPT-6.2 Sol could not respond (authentication failed). Opus 5.6 answered.';
  await find(app, 'Disk usage report');
  await expect(why(app)).toHaveText(said);
  await chipSays(app, 'Opus 5.6', 'High');

  await openModels(app);
  await expect(covered(app)).toHaveText(said);
  await row(app, 'GPT-6.2 Sol').click();
  await expect(why(app)).toHaveText(said);
  await chipSays(app, 'Opus 5.6', 'High');

  await openModels(app);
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
  [
    'setEffort',
    async (page: Page) => {
      await chip(page).click();
      const { x, y } = await stopOf(page, 'Low');
      // The same refusal twice puts the slider back each time.
      for (let i = 0; i < 2; i++) {
        await page.mouse.click(x, y);
        await expect(covered(page)).toHaveText('Opus 5.6 does not offer low effort');
        await expect(level(page)).toHaveText('Medium');
        await expect(slider(page)).toHaveAttribute('aria-valuetext', 'Medium');
      }
      await close(page);
    },
    'Opus 5.6 does not offer low effort',
  ],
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
    await chip(page).click();
    await expect(why(page)).toHaveCount(0);
  });
}

/** Gives Opus 5.6 other levels at the wire, as the fixture has no such model. */
async function giveOpus(app: Page, core: string, efforts: Effort[]) {
  await app.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    const lists = new Set<number>();
    socket.onMessage((sent) => {
      const { id, method } = JSON.parse(String(sent)) as ListCall;
      if (method === 'models') lists.add(id);
      server.send(sent);
    });
    server.onMessage((received) => {
      const message = JSON.parse(String(received)) as { id: number; result: ModelList };
      if (lists.has(message.id)) {
        for (const { models } of message.result.groups) {
          for (const one of models) if (one.name === 'Opus 5.6') one.efforts = efforts;
        }
      }
      socket.send(JSON.stringify(message));
    });
  });
  await app.reload();
}

test('a model with one level has its name on the card and no slider', async ({ app, core }) => {
  await giveOpus(app, core, ['medium']);
  await orbit(app);
  await chipSays(app, 'Opus 5.6', 'Medium');
  await app.keyboard.press('Control+Shift+E');
  await expect(level(app)).toHaveText('Medium');
  await expect(slider(app)).toHaveCount(0);
  await expect(model(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+E');
  await expect(picker(app)).toBeHidden();
});

test('a level that the model does not have shows no knob, and a press takes a level', async ({
  app,
  core,
}) => {
  await giveOpus(app, core, ['low', 'high']);
  await orbit(app);
  await chip(app).click();
  await expect(level(app)).toHaveText('Medium');
  await expect(slider(app).locator('.eff-knob, .eff-fill')).toHaveCount(0);
  await app.keyboard.press('End');
  await expect(slider(app).locator('.eff-knob')).toBeVisible();
  await chipSays(app, 'Opus 5.6', 'High');
});

for (const height of [900, 600]) {
  test(`the drop-down keeps its place when its page changes, ${height} px high`, async ({ app }) => {
    await app.setViewportSize({ width: 900, height });
    await orbit(app);
    await chipSays(app, 'Opus 5.6', 'Medium');
    /** The edge at the chip, which is under it, and its left one. */
    const place = async () => {
      const box = (await picker(app).boundingBox())!;
      return { x: Math.round(box.x), bottom: Math.round(box.y + box.height) };
    };
    const inside = () => expect(picker(app)).toBeInViewport({ ratio: 1 });
    await chip(app).click();
    await expect.poll(async () => (await picker(app).boundingBox())!.width).toBe(300);
    const at = await place();
    expect(at.bottom).toBeLessThanOrEqual((await chip(app).boundingBox())!.y);

    await model(app).click();
    await expect.poll(place).toEqual(at);
    await inside();
    await app.keyboard.press('Control+Shift+A');
    await expect.poll(place).toEqual(at);
    await inside();
    await app.keyboard.press('Escape');
    await expect(level(app)).toBeVisible();
    await expect.poll(place).toEqual(at);
  });
}

test('the models have one size, with their list, without one and while it loads', async ({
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
    return { result: { groups: [], efforts: [] } };
  });
  await openModels(page);
  const size = async () => {
    const { width, height } = (await picker(page).boundingBox())!;
    return { width: Math.round(width), height: Math.round(height) };
  };
  await expect.poll(size).toEqual({ width: 300, height: 372 });
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect.poll(size).toEqual({ width: 300, height: 372 });
  await page.keyboard.press('Escape');
  await close(page);

  mode = 'loading';
  await page.keyboard.press('Control+Shift+M');
  await expect(picker(page)).toBeVisible();
  await expect.poll(size).toEqual({ width: 300, height: 372 });
  await page.keyboard.press('Escape');

  mode = 'empty';
  await page.keyboard.press('Control+Shift+M');
  await expect(picker(page).getByText('No model in the list.')).toBeVisible();
  await expect(picker(page).getByRole('button', { name: 'Edit list' })).toBeVisible();
  await expect.poll(size).toEqual({ width: 300, height: 372 });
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
  await expect(title(app)).toHaveText('Juno');
  await app.keyboard.press('Control+Shift+M');
  await expect(borrowed).toHaveCount(1);
  await app.keyboard.press('Escape');

  await orbit(app);
  await app.keyboard.press('Control+Shift+M');
  await expect(options.first()).toBeVisible();
  await expect(borrowed).toHaveCount(0);
  await app.keyboard.press('Escape');

  // A draft has no conversation yet: its bot says whose list it is.
  await app.keyboard.press('Alt+n');
  await expect(app.getByRole('main').locator('.say')).toContainText('Orbit');
  await app.keyboard.press('Control+Shift+M');
  await expect(options.first()).toBeVisible();
  await expect(borrowed).toHaveCount(0);
});
