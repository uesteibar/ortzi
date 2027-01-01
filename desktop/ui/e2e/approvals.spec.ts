// The approvals in the composer's drop-down. On the fixture Orbit is set to Smart and Ledger to Off.
import type { Page } from '@playwright/test';
import { botRow, expect, slowHistory, test } from './harness';

const CONTROLS = 'Model, effort and approvals';
const chip = (app: Page) => app.getByTitle(CONTROLS, { exact: true });
/** The chip marks approvals that are Off, and no other choice. */
const shield = (app: Page) => chip(app).locator('.lucide-shield-off');
const picker = (app: Page) => app.getByRole('dialog', { name: CONTROLS, exact: true });
/** The row of the card with the choice in use, which opens the page. */
const onCard = (app: Page) => picker(app).locator('.cc-ask');
const part = (app: Page) => picker(app).getByRole('radiogroup', { name: /^Approvals/ });
const choices = (app: Page) => part(app).getByRole('radio');
const choice = (app: Page, name: string) => part(app).getByRole('radio', { name, exact: true });
const inUse = (app: Page) => part(app).getByRole('radio', { checked: true });
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const title = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });

async function session(app: Page, bot: string, name: string) {
  await botRow(app, bot).click();
  await sessions(app).locator('.srow[data-session]', { hasText: name }).click();
  await expect(title(app)).toContainText(name);
}

async function botChat(app: Page, bot: string) {
  await botRow(app, bot).click();
  await expect(title(app)).toHaveText(bot);
}

async function close(app: Page) {
  await app.keyboard.press('Escape');
  await expect(picker(app)).toBeHidden();
}

/** With the mouse: the chip, and the row of the card. */
async function openPage(app: Page) {
  if (!(await picker(app).isVisible())) await chip(app).click();
  await onCard(app).click();
  await expect(inUse(app)).toBeFocused();
}

/** Takes a choice on the page. The drop-down stays open, on the card. */
async function take(app: Page, name: string) {
  await openPage(app);
  await choice(app, name).click();
  await expect(onCard(app).locator('.cc-v')).toHaveText(name);
  await expect(onCard(app)).toBeFocused();
}

/** Each choice of the page with its line. */
const lines = (app: Page) =>
  choices(app).evaluateAll((all) =>
    all.map((one) => [
      one.getAttribute('aria-label'),
      document.getElementById(one.getAttribute('aria-describedby')!)!.textContent,
    ]),
  );

test('a session asks as its bot is set, or runs without asking', async ({ app }) => {
  await session(app, 'Orbit', 'MER-366');
  await chip(app).click();
  await expect(onCard(app)).toHaveText('Approvals · this chatAsk');
  await openPage(app);

  await expect(part(app)).toHaveAccessibleName('Approvals · this chat');
  expect(await lines(app)).toEqual([
    ['Ask', 'As Orbit is set: Smart'],
    ['Off', 'Run without asking, in this chat only'],
  ]);
  await expect(inUse(app)).toHaveAccessibleName('Ask');
  await expect(shield(app)).toHaveCount(0);

  await choice(app, 'Off').click();
  await expect(onCard(app)).toHaveText('Approvals · this chatOff');
  await expect(shield(app)).toBeVisible();
  await close(app);
  await expect(field(app)).toBeFocused();
});

test('the bot chat sets the mode that the sessions of the bot ask by', async ({ app }) => {
  await botChat(app, 'Orbit');
  await openPage(app);

  await expect(part(app)).toHaveAccessibleName('Approvals · every chat of Orbit');
  expect(await lines(app)).toEqual([
    ['Manual', 'Ask before every risky action'],
    ['Smart', 'Judge each action, ask when in doubt'],
    ['Off', 'Run without asking'],
  ]);
  await expect(inUse(app)).toHaveAccessibleName('Smart');
  await choice(app, 'Manual').click();
  await expect(onCard(app)).toHaveText('Approvals · every chat of OrbitManual');
  await close(app);

  await session(app, 'Orbit', 'MER-366');
  await openPage(app);
  await expect(inUse(app)).toHaveAccessibleDescription('As Orbit is set: Manual');
});

test('a session of a bot that is Off is Off, and says where to change that', async ({ app }) => {
  await session(app, 'Ledger', 'Q4 summary');
  await expect(shield(app)).toBeVisible();
  await expect(chip(app)).toHaveAccessibleName(/approvals Off$/);

  await app.keyboard.press('Control+Shift+A');
  await expect(inUse(app)).toHaveAccessibleName('Off');
  await expect(inUse(app)).toBeFocused();
  await expect(choice(app, 'Ask')).toBeDisabled();
  await expect(choice(app, 'Ask')).toContainText('Ledger is set to Off. Change it in its bot chat.');
  // The keys do not stop on a choice that cannot be taken.
  await app.keyboard.press('ArrowLeft');
  await expect(inUse(app)).toBeFocused();
});

test('a new session starts on Ask, and keeps what was chosen for it', async ({ app }) => {
  await session(app, 'Orbit', 'MER-366');
  await app.keyboard.press('Control+n');
  await openPage(app);
  await expect(inUse(app)).toHaveAccessibleName('Ask');
  await app.keyboard.press('Escape');

  await take(app, 'Off');
  await close(app);
  await expect(shield(app)).toBeVisible();
  // The choice stays with the draft while he looks elsewhere.
  await botChat(app, 'Orbit');
  await expect(shield(app)).toHaveCount(0);
  await session(app, 'Orbit', 'MER-366');
  await app.keyboard.press('Control+n');
  await expect(shield(app)).toBeVisible();

  await field(app).fill('Run the checks.');
  await app.keyboard.press('Enter');
  await expect(title(app)).toContainText('Run the checks');
  await expect(shield(app)).toBeVisible();
});

test('the page gives way to the card when the settings are not known any more', async ({
  app,
  core,
}) => {
  // The core forgets them when it loses the gateway. The fixture never does: this says it for it.
  let forget = () => {};
  await app.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    server.onMessage((received) => {
      const message = JSON.parse(String(received));
      if (message.event === 'conversation') {
        forget = () => {
          message.payload.composer.approvals = null;
          socket.send(JSON.stringify(message));
        };
      }
      socket.send(received);
    });
  });
  await app.reload();
  await session(app, 'Orbit', 'MER-366');
  await openPage(app);
  forget();

  await expect(part(app)).toHaveCount(0);
  await expect(onCard(app)).toHaveCount(0);
  await expect(picker(app).locator('.cc-model')).toBeVisible();
  // The keys are still in the drop-down.
  await app.keyboard.press('Tab');
  await expect(picker(app).locator(':focus')).toHaveCount(1);
  await close(app);
});

test('⇧⌘A opens on the choice in use and closes, and the sheet and the finder have it', async ({
  app,
}) => {
  await session(app, 'Orbit', 'MER-366');
  await expect(chip(app)).toHaveAccessibleName(/approvals Ask$/);

  await app.keyboard.press('Control+Shift+A');
  await expect(inUse(app)).toBeFocused();
  await app.keyboard.press('ArrowDown');
  await app.keyboard.press('Enter');
  await expect(onCard(app)).toContainText('Off');
  await expect(onCard(app)).toBeFocused();
  await app.keyboard.press('Control+Shift+A');
  await expect(inUse(app)).toHaveAccessibleName('Off');
  await app.keyboard.press('Control+Shift+A');
  await expect(picker(app)).toBeHidden();
  await expect(field(app)).toBeFocused();

  await app.keyboard.press('Control+/');
  const sheet = app.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet.locator('.help-r', { hasText: 'Change the approvals' })).toContainText('A');
  await app.keyboard.press('Escape');

  await app.keyboard.press('Control+k');
  await app.keyboard.type('change the approvals');
  const finder = app.getByRole('dialog', { name: 'Search' });
  await expect(finder.getByRole('option').first()).toContainText('Change the approvals');
  await app.keyboard.press('Enter');
  await expect(inUse(app)).toBeFocused();
});

/** As while a chat that opens again has its approvals read: it comes without them until `read`. */
async function approvalsLate(app: Page, bridge: string) {
  const held: string[] = [];
  let holding = true;
  let send = (_message: string) => {};
  await app.routeWebSocket(bridge, (socket) => {
    const core = socket.connectToServer();
    send = (message) => socket.send(message);
    core.onMessage((received) => {
      const message = JSON.parse(String(received));
      if (!holding || message.event !== 'conversation') return send(String(received));
      held.push(String(received));
      message.payload.composer.approvals = null;
      send(JSON.stringify(message));
    });
  });
  await app.reload();
  return () => {
    holding = false;
    for (const message of held.splice(0)) send(message);
  };
}

const KEY = 'Control+Shift+A';

test('⇧⌘A before the approvals are read opens their page when they are', async ({ app, core }) => {
  const read = await approvalsLate(app, core);
  await session(app, 'Orbit', 'MER-366');
  await app.keyboard.press(KEY);
  // Once more, for want of an answer: it still waits.
  await app.keyboard.press(KEY);
  await expect(picker(app)).toBeHidden();

  read();
  await expect(inUse(app)).toBeFocused();
  await expect(inUse(app)).toHaveAccessibleName('Ask');
});

test('⇧⌘A before the chat is here opens its page, and not that of the one before', async ({
  app,
  core,
}) => {
  const history = await slowHistory(app, core);
  await app.reload();
  await session(app, 'Orbit', 'MER-366');
  history.hold();
  await botRow(app, 'Ledger').click();
  await app.keyboard.press(KEY);
  await expect(picker(app)).toBeHidden();

  history.arrive();
  await expect(title(app)).toHaveText('Ledger');
  await expect(inUse(app)).toHaveAccessibleName('Off');
});

/** What he does next, after which the waiting key opens nothing. */
const ELSE: [string, (app: Page) => Promise<unknown>][] = [
  ['goes to another chat and back', async (app) => {
    await botRow(app, 'Ledger').click();
    await session(app, 'Orbit', 'MER-366');
  }],
  ['types', (app) => app.keyboard.type('a')],
  ['clicks in the chat', (app) => title(app).click()],
  ['scrolls', async (app) => {
    await app.getByRole('main').hover();
    await app.evaluate(() => {
      addEventListener('wheel', () => (document.body.dataset.wheeled = ''), { once: true });
    });
    await app.mouse.wheel(0, -100);
    // The wheel is not waited for by itself.
    await expect(app.locator('body[data-wheeled]')).toBeAttached();
  }],
  ['leaves the window', (app) => app.evaluate(() => window.dispatchEvent(new Event('blur')))],
];

for (const [does, act] of ELSE) {
  test(`a waiting ⇧⌘A is dropped when he ${does}`, async ({ app, core }) => {
    const read = await approvalsLate(app, core);
    await session(app, 'Orbit', 'MER-366');
    await app.keyboard.press(KEY);
    await act(app);

    read();
    await expect(chip(app)).toHaveAccessibleName(/approvals Ask$/);
    await expect(picker(app)).toBeHidden();
  });
}
