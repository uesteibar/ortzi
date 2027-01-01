// What VoiceOver hears: a new reply once and whole, a new request once, and nothing when a chat
// opens or when older rows load. A screen reader says what changes in a live region and an alert as
// it comes into the page, so the page is watched for exactly that.
import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const REPLY =
  'Got it. This is a sample reply from the fixture backend, streamed in small chunks so that the screens can be built against it.';
const LOADING = 'Loading';

/** Writes down every text that a screen reader would say by itself. */
function listen() {
  const heard: string[] = [];
  Object.assign(window, { heard });
  /** What a role says of its changes when the element does not say it itself. */
  const implied: Record<string, string> = { alert: 'assertive', status: 'polite', log: 'polite' };
  const region = (node: Node) => {
    for (let el = node instanceof Element ? node : node.parentElement; el; el = el.parentElement) {
      const live = el.getAttribute('aria-live') ?? implied[el.getAttribute('role') ?? ''];
      if (live) return live === 'off' ? null : el;
    }
    return null;
  };
  const say = (text: string | null) => void (text?.trim() && heard.push(text.trim()));
  new MutationObserver((records) => {
    for (const record of records) {
      if (record.type === 'characterData') {
        if (region(record.target)) say(record.target.textContent);
        continue;
      }
      for (const node of record.addedNodes) {
        const live = region(node);
        if (live && live !== node) say(node.textContent);
        // An alert is said as it comes, with what it holds. Other new regions are not.
        else if (node instanceof Element) {
          const alerts = [...node.querySelectorAll('[role="alert"]')];
          if (node.matches('[role="alert"]')) alerts.push(node);
          for (const alert of alerts) say(alert.textContent);
        }
      }
    }
  }).observe(document, { childList: true, subtree: true, characterData: true });
}

/** All that was said, but for the lines that say that something loads. */
const heard = (page: Page) =>
  page.evaluate(
    (loading) =>
      (window as unknown as { heard: string[] }).heard.filter((t) => !t.startsWith(loading)),
    LOADING,
  );
const forget = (page: Page) =>
  page.evaluate(() => void ((window as unknown as { heard: string[] }).heard.length = 0));
/** Time for what must not happen. */
const settle = (page: Page) => page.waitForTimeout(600);

const main = (app: Page) => app.getByRole('main');
const composer = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const card = (app: Page) => main(app).getByRole('group', { name: /waiting for you$/ });
const log = (app: Page) => main(app).getByRole('log', { name: 'Messages' });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });

async function open(app: Page, bot: string) {
  await botRow(app, bot).click();
  await expect(composer(app)).toHaveAttribute('placeholder', `Message ${bot}`);
}

async function send(app: Page, text: string) {
  await composer(app).fill(text);
  await composer(app).press('Enter');
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(listen);
  await page.reload();
});

test('a new reply is said once, when it is whole', async ({ app }) => {
  await open(app, 'Civic');
  await settle(app);
  await forget(app);
  await send(app, 'hello');
  await expect(log(app)).toContainText(REPLY);
  await settle(app);
  expect(await heard(app)).toEqual([`Civic: ${REPLY}`]);
});

test('a second reply is said, and not the first again', async ({ app }) => {
  await open(app, 'Civic');
  await send(app, 'hello');
  await expect.poll(() => heard(app)).toContain(`Civic: ${REPLY}`);
  await forget(app);
  await send(app, 'again');
  await expect.poll(() => heard(app)).toContain(`Civic: ${REPLY}`);
  await settle(app);
  expect(await heard(app)).toEqual([`Civic: ${REPLY}`]);
});

test('nothing is said when a chat opens or he changes chats', async ({ app }) => {
  await open(app, 'Civic');
  await send(app, 'hello');
  await expect.poll(() => heard(app)).toContain(`Civic: ${REPLY}`);
  await forget(app);
  for (const bot of ['Orbit', 'Civic', 'Sentinel', 'Civic']) {
    await botRow(app, bot).click();
    // With a turn running there or not.
    await expect(composer(app)).toHaveAttribute('placeholder', new RegExp(bot));
    await expect(log(app).locator('.row').first()).toBeVisible();
    await settle(app);
  }
  expect(await heard(app)).toEqual([]);
});

test('nothing is said when older messages load', async ({ app }) => {
  await botRow(app, 'Sentinel').click();
  await sessions(app)
    .getByRole('button', { name: /Home server migration log/ })
    .click();
  const newest = () =>
    log(app)
      .locator('.slot[data-item]')
      .evaluateAll((slots) =>
        Math.max(...slots.map((s) => Number((s as HTMLElement).dataset.item))),
      );
  await expect.poll(newest).toBe(39);
  await forget(app);
  await app.keyboard.press('Control+ArrowUp');
  // The older rows are in: the newest one is further from the first.
  await app.locator('[data-act="newest"]').click();
  await expect.poll(newest).toBeGreaterThan(39);
  await settle(app);
  expect(await heard(app)).toEqual([]);
});

test('a new request is said once, and not again as it waits', async ({ app }) => {
  await app.clock.install();
  await app.reload();
  await open(app, 'Civic');
  await app.clock.runFor(1000);
  await forget(app);
  await send(app, 'ask key');
  await expect(card(app)).toBeVisible();
  const title = await card(app).getByRole('heading').innerText();
  await expect(card(app).getByRole('alert')).toHaveText(title);
  // The card says how long it has waited: that goes on, and is not said.
  await app.clock.fastForward('03:00');
  await expect(card(app)).toContainText('Waiting 3 min');
  expect(await heard(app)).toEqual([title]);
});

test('a request that waits when the chat opens is not said', async ({ app }) => {
  await open(app, 'Civic');
  await send(app, 'ask key');
  await expect(card(app)).toBeVisible();
  await open(app, 'Orbit');
  await forget(app);
  await botRow(app, 'Civic').click();
  await expect(card(app)).toBeVisible();
  await settle(app);
  await expect(card(app).getByRole('alert')).toHaveCount(0);
  expect(await heard(app)).toEqual([]);
});

test('the next request of an open chat is said', async ({ app }) => {
  await open(app, 'Civic');
  await send(app, 'ask key');
  await expect(card(app)).toBeVisible();
  await open(app, 'Orbit');
  await botRow(app, 'Civic').click();
  await card(app).getByRole('button', { name: 'Skip' }).click();
  await expect(card(app)).toHaveCount(0);
  // The turn that asked goes on to its end: the next message starts one that asks again.
  await expect(composer(app)).toHaveAttribute('placeholder', 'Message Civic');
  await forget(app);
  await send(app, 'ask code');
  await expect(card(app)).toBeVisible();
  const title = await card(app).getByRole('heading').innerText();
  await expect.poll(() => heard(app)).toContain(title);
  await settle(app);
  expect((await heard(app)).filter((t) => t === title)).toHaveLength(1);
});

/** The names and texts of the accessibility tree under the list of messages, in order. */
async function tree(app: Page) {
  const cdp = await app.context().newCDPSession(app);
  const { nodes } = await cdp.send('Accessibility.getFullAXTree');
  await cdp.detach();
  const byId = new Map(nodes.map((n) => [n.nodeId, n]));
  const list = nodes.find((n) => n.role?.value === 'log')!;
  const texts: string[] = [];
  const walk = (node: (typeof nodes)[number]) => {
    if (node.role?.value === 'StaticText') texts.push(String(node.name?.value));
    for (const id of node.childIds ?? []) walk(byId.get(id)!);
  };
  walk(list);
  const live = list.properties?.find((p) => p.name === 'live')?.value.value ?? 'off';
  return { texts, live };
}

test('the list is a silent log in which each message names who says it', async ({ app }) => {
  await open(app, 'Civic');
  await send(app, 'hello');
  await expect(log(app)).toContainText(REPLY);
  // Its newest words are lighter until its reveal ends, each a text of its own in the tree.
  await expect(log(app).locator('.body span[style]')).toHaveCount(0);
  const { texts, live } = await tree(app);
  expect(live).toBe('off');
  // His own message: who, when, what.
  expect(texts.slice(texts.indexOf('hello') - 2, texts.indexOf('hello') + 1)).toEqual([
    'You:',
    expect.stringMatching(/^\d\d:\d\d$/),
    'hello',
  ]);
  expect(texts[texts.indexOf(REPLY) - 1]).toBe('Civic:');
});

test.describe('copying', () => {
  test.use({ permissions: ['clipboard-read', 'clipboard-write'] });

  test('takes the messages and not who says them', async ({ app }) => {
    await open(app, 'Civic');
    await send(app, 'hello');
    await expect.poll(() => heard(app)).toContain(`Civic: ${REPLY}`);
    // All of the page, as ⌘A would take it: the rows and what is announced.
    await app.evaluate(() => window.getSelection()!.selectAllChildren(document.body));
    await app.keyboard.press('Control+c');
    const copied = await app.evaluate(() => navigator.clipboard.readText());
    expect(copied).toContain('hello');
    expect(copied).toContain(REPLY);
    expect(copied).not.toContain('You:');
    expect(copied).not.toContain('Civic:');
  });
});
