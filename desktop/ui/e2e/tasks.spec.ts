// What a conversation runs in the background: one line on the composer, and its list.
import type { Locator, Page } from '@playwright/test';
import type { Push, Task } from '../src/core/types';
import { botRow, expect, test } from './harness';

/** The fixture's first task ends four seconds after its conversation opens. */
const ENDS = { timeout: 10_000 };

const main = (app: Page) => app.getByRole('main');
const line = (app: Page) => main(app).getByRole('button', { name: /tasks? running$/ });
const list = (app: Page) => main(app).getByRole('list', { name: 'Running tasks' });
const rows = (app: Page) => list(app).getByRole('listitem');

async function openConversation(app: Page) {
  await botRow(app, 'Orbit').click();
  await app
    .getByRole('complementary', { name: 'Sessions' })
    .locator('.srow', { hasText: 'MER-378' })
    .click();
}

test('the line counts the tasks, opens their list and follows a task that ends', async ({ app }) => {
  await openConversation(app);
  await expect(line(app)).toHaveText('2 tasks running');
  await expect(line(app)).toHaveAttribute('aria-expanded', 'false');
  await expect(list(app)).toHaveCount(0);

  await line(app).click();
  await expect(line(app)).toHaveAttribute('aria-expanded', 'true');
  await expect(rows(app)).toHaveCount(2);
  await expect(rows(app).nth(0)).toContainText('cargo test --workspace');
  await expect(rows(app).nth(0)).toContainText(/3m \d\ds/);
  await expect(rows(app).nth(0).getByRole('img', { name: 'Terminal' })).toHaveCount(1);
  await expect(rows(app).nth(1)).toContainText('Check the migration against the old filters');
  await expect(rows(app).nth(1).getByRole('img', { name: 'Agent' })).toHaveCount(1);

  // The transcript ends above the list: its last row is whole.
  const last = main(app).locator('.slot').last();
  await expect
    .poll(async () => {
      const row = (await last.boundingBox())!;
      return (await list(app).boundingBox())!.y - (row.y + row.height);
    })
    .toBeGreaterThanOrEqual(0);

  await expect(line(app)).toHaveText('1 task running', ENDS);
  await expect(rows(app)).toHaveCount(1);
  await expect(rows(app)).toContainText('Check the migration against the old filters');

  await line(app).click();
  await expect(list(app)).toHaveCount(0);
  await expect(line(app)).toHaveAttribute('aria-expanded', 'false');
});

test('the line goes away when nothing runs', async ({ app, core }) => {
  // The fixture's second task does not end, so the core's word that one did becomes "none runs".
  await app.routeWebSocket(core, (socket) => {
    socket.connectToServer().onMessage((message) => {
      const push = JSON.parse(String(message)) as Push;
      if ('event' in push && push.event === 'patch' && push.payload.change.type === 'tasksChanged') {
        push.payload.change.tasks = [];
      }
      socket.send(JSON.stringify(push));
    });
  });
  await app.reload();
  await openConversation(app);
  await line(app).click();
  await expect(rows(app)).toHaveCount(2);

  await expect(line(app)).toHaveCount(0, ENDS);
  await expect(list(app)).toHaveCount(0);
});

const REFUSAL = 'The gateway cannot stop this one';

/** Holds each `stopTask` until the test answers it: passed on, or refused. */
async function holdStops(app: Page, core: string) {
  const orders: { pass(): void; refuse(): void }[] = [];
  await app.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    socket.onMessage((message) => {
      const { id, method } = JSON.parse(String(message)) as { id: number; method: string };
      if (method !== 'stopTask') return server.send(message);
      const error = { type: 'refused', reason: REFUSAL };
      orders.push({
        pass: () => server.send(message),
        refuse: () => socket.send(JSON.stringify({ id, error })),
      });
    });
  });
  await app.reload();
  return orders;
}

test('X stops the focused task: it says so until the task leaves', async ({ app, core }) => {
  const orders = await holdStops(app, core);
  await openConversation(app);
  await line(app).click();
  const [tests, review] = [rows(app).nth(0), rows(app).nth(1)];
  await expect(tests).toBeFocused();
  // Only a task that the gateway can stop has the control.
  await expect(tests.getByRole('button', { name: 'Stop' })).toHaveCount(0);
  await expect(review.getByRole('button', { name: 'Stop' })).toBeVisible();
  await app.keyboard.press('x');

  await app.keyboard.press('ArrowDown');
  await expect(review).toBeFocused();
  await app.keyboard.press('x');
  await expect(review.getByRole('button', { name: 'Stopping…' })).toBeDisabled();
  await app.keyboard.press('x');
  expect(orders).toHaveLength(1);

  // Closed and opened again, the order is still out.
  await app.keyboard.press('Escape');
  await expect(list(app)).toHaveCount(0);
  await line(app).click();
  await expect(review.getByRole('button', { name: 'Stopping…' })).toBeDisabled();

  orders[0]!.pass();
  await expect(rows(app).filter({ hasText: 'Check the migration' })).toHaveCount(0);
});

test('a refused stop shows why on its row, and can be asked again', async ({ app, core }) => {
  const orders = await holdStops(app, core);
  await openConversation(app);
  await line(app).click();
  const review = rows(app).filter({ hasText: 'Check the migration' });
  await review.getByRole('button', { name: 'Stop' }).click();
  await expect(review.getByRole('button', { name: 'Stopping…' })).toBeDisabled();

  orders[0]!.refuse();
  await expect(review).toContainText(REFUSAL);
  await expect(review.getByRole('button', { name: 'Stop' })).toBeEnabled();
  await expect(review).toBeFocused();
});

/** Both tasks stay for the whole test, each as `edit` has it. */
async function holdTasks(app: Page, core: string, edit: (task: Task) => Task = (task) => task) {
  let first: Task[] | undefined;
  await app.routeWebSocket(core, (socket) => {
    socket.connectToServer().onMessage((message) => {
      const seen = JSON.parse(String(message), (key, value: unknown) => {
        if (key !== 'tasks' || !Array.isArray(value)) return value;
        if (!first && value.length === 2) first = (value as Task[]).map(edit);
        return value.length ? first : value;
      }) as unknown;
      socket.send(JSON.stringify(seen));
    });
  });
  await app.reload();
}

const block = (row: Locator) => row.getByRole('group', { name: /^Full (command|goal)$/ });
const toggle = (row: Locator) => row.getByRole('button', { name: /full (command|goal)$/ });

test('a press on a row shows the whole command or goal, and a second one hides it', async ({ app, core }) => {
  await holdTasks(app, core);
  await openConversation(app);
  await line(app).click();
  const [tests, review] = [rows(app).nth(0), rows(app).nth(1)];
  await expect(toggle(tests)).toHaveAccessibleName('Show full command');
  await expect(toggle(review)).toHaveAccessibleName('Show full goal');
  await expect(block(tests)).toHaveCount(0);

  await tests.getByText('cargo test --workspace').click();
  await expect(toggle(tests)).toHaveAttribute('aria-expanded', 'true');
  // Line breaks are kept, and a tall command scrolls inside its own box.
  expect(await block(tests).innerText()).toContain('cargo test --workspace\n  --locked');
  await expect(block(tests)).toContainText('see target/test-run.log');
  expect((await block(tests).boundingBox())!.height).toBeLessThanOrEqual(200);
  await expect(block(tests)).toHaveCSS('font-family', /mono/i);
  await expect(block(review)).toHaveCount(0);

  await review.getByText('Check the migration').click();
  await expect(block(review)).toContainText('Report every filter that matches other rows');
  await expect(block(review)).not.toHaveCSS('font-family', /mono/i);
  await expect(block(tests)).toBeVisible();
  await expect(list(app)).not.toContainText('The gateway sent only the start');

  await toggle(tests).click();
  await expect(block(tests)).toHaveCount(0);
  await expect(block(review)).toBeVisible();
});

test('Enter and Space open the focused row, and the arrows still move', async ({ app, core }) => {
  await holdTasks(app, core);
  await openConversation(app);
  await line(app).click();
  const [tests, review] = [rows(app).nth(0), rows(app).nth(1)];
  await expect(tests).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(block(tests)).toBeVisible();
  await app.keyboard.press('Space');
  await expect(block(tests)).toHaveCount(0);
  await app.keyboard.press('Space');
  await app.keyboard.press('ArrowDown');
  await expect(review).toBeFocused();
  await app.keyboard.press('Enter');
  await expect(block(review)).toBeVisible();
  await expect(block(tests)).toBeVisible();

  await app.keyboard.press('Escape');
  await expect(list(app)).toHaveCount(0);
  await line(app).click();
  await expect(toggle(rows(app).nth(0))).toHaveAttribute('aria-expanded', 'false');
  await expect(block(rows(app).nth(1))).toHaveCount(0);
});

test('selecting text in the open block, and pressing Stop, leave the row as it is', async ({ app, core }) => {
  await holdTasks(app, core);
  await openConversation(app);
  await line(app).click();
  const review = rows(app).nth(1);
  await review.getByRole('button', { name: 'Stop' }).click();
  await expect(toggle(review)).toHaveAttribute('aria-expanded', 'false');

  const tests = rows(app).nth(0);
  await toggle(tests).click();
  const box = (await block(tests).boundingBox())!;
  await app.mouse.move(box.x + 12, box.y + 16);
  await app.mouse.down();
  await app.mouse.move(box.x + 160, box.y + 40, { steps: 5 });
  await app.mouse.up();
  expect(await app.evaluate(() => String(getSelection()))).toContain('--locked');
  await expect(block(tests)).toBeVisible();
  await block(tests).click();
  await expect(block(tests)).toBeVisible();
});

test('a command that is only known in part says so', async ({ app, core }) => {
  await holdTasks(app, core, (task) => ({ ...task, detailCut: true }));
  await openConversation(app);
  await line(app).click();
  await expect(list(app)).not.toContainText('The gateway sent only the start');
  await toggle(rows(app).nth(0)).click();
  await expect(rows(app).nth(0)).toContainText('The gateway sent only the start');
  await expect(rows(app).nth(1)).not.toContainText('The gateway sent only the start');
});

test('opening a row brings its text into view, and a text taller than the list starts at the row', async ({ app, core }) => {
  const goal = Array.from({ length: 12 }, (_, i) => `Step ${i + 1} of the check.`).join('\n');
  await holdTasks(app, core, (task) => (task.kind === 'subagent' ? { ...task, detail: goal } : task));
  await app.setViewportSize({ width: 1440, height: 700 });
  await openConversation(app);
  await line(app).click();
  const [tests, review] = [rows(app).nth(0), rows(app).nth(1)];
  const scrolled = () => list(app).evaluate((el) => el.scrollTop);

  // What is in view stays where it is.
  await toggle(tests).click();
  await expect(block(tests)).toBeInViewport({ ratio: 1 });
  expect(await scrolled()).toBe(0);

  await toggle(review).click();
  await expect(block(review)).toBeInViewport({ ratio: 1 });

  await toggle(review).click();
  await app.setViewportSize({ width: 1440, height: 400 });
  await list(app).evaluate((el) => (el.scrollTop = 0));
  await toggle(review).click();
  await expect
    .poll(async () => Math.abs((await review.boundingBox())!.y - (await list(app).boundingBox())!.y))
    .toBeLessThanOrEqual(2);
});
