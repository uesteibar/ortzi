// Every test has its own `ortzi serve`, so it starts from the same fixture state.
import { spawn } from 'node:child_process';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test as base, expect, type Page } from '@playwright/test';
import { preview } from 'vite';

const UI = fileURLToPath(new URL('..', import.meta.url));
const TARGET = process.env.CARGO_TARGET_DIR ?? resolve(UI, '../../target');

/** A core on a free port, the fixture one without `args`. `stop` ends the process. */
export async function startCore(args: string[] = []) {
  const child = spawn(resolve(TARGET, 'debug/ortzi'), [...args, 'serve', '--port', '0'], {
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const address = await new Promise<string>((done, fail) => {
    let out = '';
    child.on('error', fail);
    child.on('exit', (code) => fail(new Error(`ortzi serve ended with ${code}`)));
    child.stdout.on('data', (data) => {
      out += String(data);
      const found = /listening on (ws:\/\/\S+)/.exec(out);
      if (found) done(found[1]!);
    });
  });
  const stop = () =>
    new Promise<void>((done) => {
      child.removeAllListeners('exit');
      child.once('exit', () => done());
      child.kill();
    });
  return { address, stop };
}

/** The built UI on a free port. */
export async function startSite() {
  const server = await preview({ root: UI, preview: { port: 0 }, logLevel: 'error' });
  const address = server.httpServer.address();
  if (!address || typeof address === 'string') throw new Error('The preview server has no port');
  return { url: `http://127.0.0.1:${address.port}`, stop: () => server.close() };
}

type Fixtures = { core: string; app: Page; problems: string[] };
type WorkerFixtures = { site: string };

export const test = base.extend<Fixtures, WorkerFixtures>({
  site: [
    async ({}, use) => {
      const site = await startSite();
      await use(site.url);
      await site.stop();
    },
    { scope: 'worker' },
  ],
  core: async ({}, use) => {
    const core = await startCore();
    await use(core.address);
    await core.stop();
  },
  /** Console errors and uncaught exceptions. Every test ends with none. */
  problems: async ({ page }, use) => {
    const problems: string[] = [];
    page.on('console', (m) => void (m.type() === 'error' && problems.push(m.text())));
    page.on('pageerror', (e) => void problems.push(e.message));
    await use(problems);
    expect(problems).toEqual([]);
  },
  app: async ({ page, site, core, problems }, use) => {
    void problems;
    await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
    await expect(botRow(page, 'Orbit')).toBeVisible();
    await use(page);
  },
});

export { expect };

/** A gateway that takes its time to read a history: snapshots are held back until `arrive`. */
export async function slowHistory(page: Page, bridge: string) {
  const held: string[] = [];
  let holding = false;
  let send = (_message: string) => {};
  await page.routeWebSocket(bridge, (socket) => {
    const core = socket.connectToServer();
    send = (message) => socket.send(message);
    core.onMessage((message) => {
      const text = String(message);
      if (holding && (JSON.parse(text) as { event?: string }).event === 'conversation') {
        held.push(text);
      } else send(text);
    });
  });
  return {
    hold: () => void (holding = true),
    arrive() {
      holding = false;
      for (const message of held.splice(0)) send(message);
    },
  };
}

/**
 * A gateway that refuses a message after it was shown: the demo refuses at once, so the word comes
 * here as a change of its own, as a gateway's does. Reload the page after this.
 */
export async function refuseLate(page: Page, bridge: string) {
  await page.routeWebSocket(bridge, (socket) => {
    const core = socket.connectToServer();
    /** Conversation id → the patches that were added to it. */
    const added = new Map<string, number>();
    core.onMessage((message) => {
      const push = JSON.parse(String(message)) as {
        event?: string;
        payload?: {
          conversationId: string;
          revision: number;
          change: { type: string; item?: { body: { notSent?: unknown } } };
        };
      };
      if (push.event !== 'patch') return void socket.send(String(message));
      const patch = push.payload!;
      patch.revision += added.get(patch.conversationId) ?? 0;
      const item = patch.change.type === 'itemAdded' ? patch.change.item : undefined;
      if (!item?.body.notSent) return void socket.send(JSON.stringify(push));
      added.set(patch.conversationId, (added.get(patch.conversationId) ?? 0) + 1);
      const refusal = { ...patch, revision: patch.revision + 1, change: { type: 'itemReplaced', item } };
      const shown = { ...item, body: { ...item.body, notSent: null } };
      socket.send(JSON.stringify({ ...push, payload: { ...patch, change: { ...patch.change, item: shown } } }));
      setTimeout(() => socket.send(JSON.stringify({ ...push, payload: refusal })), 60);
    });
  });
}

const composer = (page: Page) => page.getByRole('main').getByRole('textbox', { name: 'Message' });
const inChat = (page: Page, name: string) =>
  page.getByRole('main').getByRole('button', { name, exact: true });

/**
 * The running reply of MER-378 streams, so it comes in from its start when its chat opens, and the
 * transcript grows and shifts with it. Read or measure that chat only after this.
 */
export async function runningReplyIn(page: Page) {
  const reply = page.getByRole('main').locator('.row.bot').last();
  await expect(reply).toContainText('compares the rows of both paths.');
  // The soft edge goes last.
  await expect(reply.locator('span[style]')).toHaveCount(0);
}

/** A card asks for him, and the composer under it does not: no steer wording and no Stop. */
export async function expectCalm(page: Page, placeholder: string) {
  const field = composer(page);
  await expect(field).toHaveAttribute('placeholder', placeholder);
  await expect(field).toHaveValue('');
  await expect(inChat(page, 'Stop')).toHaveCount(0);
  await expect(inChat(page, 'Queue')).toHaveCount(0);
  await expect(page.getByRole('main').locator('.status')).toHaveCount(0);
  // With text typed, the button does not steer and no key is named.
  await field.click();
  await field.fill('typed');
  await expect(inChat(page, 'Steer')).toHaveCount(0);
  await expect(page.getByRole('main').locator('.khint')).toHaveText('');
  await field.fill('');
}

/** A turn goes on and nothing waits for him. */
export async function expectSteering(page: Page, bot: string) {
  await expect(composer(page)).toHaveAttribute('placeholder', `Steer ${bot} while it works`);
  await expect(inChat(page, 'Stop')).toBeVisible();
}

export const bots = (page: Page) => page.getByRole('navigation', { name: 'Bots' });
export const botRow = (page: Page, name: string) =>
  bots(page).getByRole('button', { name: new RegExp(`^${name}\\.`) });
