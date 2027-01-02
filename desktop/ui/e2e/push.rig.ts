// Live proof of Mac push on a real Hermes v1.1.3 password rig with the real `ortzi-daemon`:
// 1. A settings change in the UI reaches `GET /v1/settings`.
// 2. The Mac's presence reaches the daemon (`others_active` seen by a second probe device).
// 3. An approval on the rig while the window is not active gives one notification call; answering
//    it removes it.
import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { botRow, bots, expect, test } from './harness';
import { installTauri } from './tauriFake';

const ROOT = fileURLToPath(new URL('../../..', import.meta.url));
const TARGET = process.env.CARGO_TARGET_DIR ?? resolve(ROOT, 'target');
const HOOK_SECRET = 'desktop-rig-push-hook-secret-1234';
const PROBE_DEVICE = '00000000-0000-4000-8000-000000009999';

test.describe.configure({ timeout: 180_000 });

interface RigInfo {
  name: string;
  http_url: string;
  auth: { username: string; password: string };
}

interface NotifCall {
  op: 'permission' | 'requestPermission' | 'show' | 'replace' | 'remove' | 'openSettings' | 'click';
  conversationId?: string;
  title?: string;
  body?: string;
  alert?: boolean;
}

function freePort(): Promise<number> {
  return new Promise((done, fail) => {
    const server = createServer();
    server.on('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      if (!addr || typeof addr === 'string') return fail(new Error('No port'));
      const port = addr.port;
      server.close(() => done(port));
    });
  });
}

function stopChild(child: ChildProcess | null): Promise<void> {
  if (!child || child.exitCode !== null) return Promise.resolve();
  return new Promise((done) => {
    child.removeAllListeners('exit');
    child.once('exit', () => done());
    child.kill();
  });
}

async function startBridge(gatewayUrl: string, token: string) {
  const child = spawn(resolve(TARGET, 'debug/ortzi'), ['--gateway', gatewayUrl, 'serve', '--port', '0'], {
    stdio: ['ignore', 'pipe', 'inherit'],
    env: { ...process.env, ORTZI_TOKEN: token },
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
  return { address, stop: () => stopChild(child) };
}

function startDriver(rigName: string) {
  const child = spawn('/usr/bin/python3', ['-B', resolve(ROOT, 'daemon/tests/rig_drive.py'), ROOT, rigName], {
    stdio: ['pipe', 'pipe', 'inherit'],
  });
  const lines = createInterface({ input: child.stdout });
  const queue: string[] = [];
  const waiters: ((line: string) => void)[] = [];
  lines.on('line', (line) => {
    const next = waiters.shift();
    if (next) next(line);
    else queue.push(line);
  });
  const readLine = () =>
    queue.length > 0
      ? Promise.resolve(queue.shift()!)
      : new Promise<string>((done) => waiters.push(done));
  return {
    async step<T extends Record<string, unknown>>(name: string): Promise<T> {
      child.stdin.write(`${name}\n`);
      return JSON.parse(await readLine()) as T;
    },
    async stop() {
      try {
        child.stdin.write('quit\n');
        child.stdin.end();
      } catch {
        // already closed
      }
      await stopChild(child);
    },
  };
}

async function startFakeRelay() {
  const child = spawn(resolve(TARGET, 'debug/ortzi-fake-relay'), ['127.0.0.1:0'], {
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  const origin = await new Promise<string>((done, fail) => {
    let out = '';
    child.on('error', fail);
    child.on('exit', (code) => fail(new Error(`ortzi-fake-relay ended with ${code}`)));
    child.stdout.on('data', (data) => {
      out += String(data);
      const line = out.trim().split('\n')[0];
      if (!line) return;
      try {
        const parsed = JSON.parse(line) as { origin?: string };
        if (parsed.origin) done(parsed.origin);
      } catch {
        // incomplete JSON line
      }
    });
  });
  return { origin, stop: () => stopChild(child) };
}

async function startDaemon(rig: RigInfo, relayOrigin: string) {
  const home = mkdtempSync(join(tmpdir(), 'ortzi-desktop-push-'));
  chmodSync(home, 0o700);
  const hookPort = await freePort();
  const appPort = await freePort();
  const daemonBin = resolve(TARGET, 'debug/ortzi-daemon');

  const configPath = join(home, 'config.toml');
  writeFileSync(
    configPath,
    [
      `gateway = "${rig.http_url}"`,
      `hook_listen = "127.0.0.1:${hookPort}"`,
      `hook_secret = "${HOOK_SECRET}"`,
      `app_listen = "127.0.0.1:${appPort}"`,
      `relay = "${relayOrigin}"`,
      '',
    ].join('\n'),
    { mode: 0o600 },
  );
  chmodSync(configPath, 0o600);

  const pwPath = join(home, 'pw');
  writeFileSync(pwPath, rig.auth.password, { mode: 0o600 });
  chmodSync(pwPath, 0o600);
  execFileSync(
    daemonBin,
    ['--home', home, 'sign-in', '--username', rig.auth.username, '--password-file', pwPath],
    { cwd: ROOT, stdio: 'inherit' },
  );
  rmSync(pwPath, { force: true });

  const child = spawn(daemonBin, ['--home', home, 'run'], {
    cwd: ROOT,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  await new Promise<void>((done, fail) => {
    let seen = '';
    const check = (data: Buffer) => {
      seen += String(data);
      if (seen.includes('apps on')) done();
    };
    child.stdout.on('data', check);
    child.stderr.on('data', check);
    child.on('error', fail);
    child.on('exit', (code) => fail(new Error(`ortzi-daemon ended early (${code}): ${seen}`)));
  });

  return {
    url: `http://127.0.0.1:${appPort}`,
    stop: async () => {
      await stopChild(child);
      rmSync(home, { recursive: true, force: true });
    },
  };
}

const settings = (page: Page) => page.getByRole('dialog', { name: 'Settings' });
const notifSection = (page: Page) => settings(page).getByRole('region', { name: 'Notifications' });
const mark = (page: Page) => bots(page).getByRole('button', { name: 'Ortzi' });

const notifCalls = (page: Page) =>
  page.evaluate(
    () => (window as unknown as { notifications: { calls: NotifCall[] } }).notifications.calls,
  );

test('Mac push against real ortzi-daemon and Hermes v1.1.3 rig: settings, presence, and approval notice', async ({
  page,
  site,
  problems,
}) => {
  void problems;
  const rigRef = process.env.ORTZI_RIG_REF || 'v1.1.3';
  const rigName = `desktop-push-${process.pid}`;
  let driver: ReturnType<typeof startDriver> | null = null;
  let bridge: Awaited<ReturnType<typeof startBridge>> | null = null;
  let daemon: Awaited<ReturnType<typeof startDaemon>> | null = null;
  let relay: Awaited<ReturnType<typeof startFakeRelay>> | null = null;

  try {
    const rawRig = execFileSync('just', ['rig-up', rigName, rigRef, 'password'], {
      cwd: ROOT,
      encoding: 'utf8',
    });
    const rig = JSON.parse(rawRig.trim().split('\n').at(-1)!) as RigInfo;

    relay = await startFakeRelay();
    daemon = await startDaemon(rig, relay.origin);
    driver = startDriver(rigName);
    const { bearer } = await driver.step<{ bearer: string }>('bearer');
    bridge = await startBridge(rig.http_url, bearer);

    const authHeaders = {
      Authorization: `Bearer ${bearer}`,
      'Content-Type': 'application/json',
    };

    await installTauri(page, {
      bridge: bridge.address,
      token: 'any',
      keychain: true,
      notificationPermission: 'granted',
      startMode: { mode: 'gateway', address: rig.http_url },
    });
    await page.goto(site);
    await expect(botRow(page, 'Alpha')).toBeVisible({ timeout: 30_000 });

    // 1. Enter daemon push address in Settings -> load switches -> toggle Alpha's bot_chat off ->
    //    verify GET /v1/settings reflects the change.
    await mark(page).click();
    await expect(notifSection(page)).toBeVisible();
    const addrField = notifSection(page).getByLabel('Push address');
    await addrField.fill(daemon.url);
    await addrField.press('Enter');

    const alphaBotChat = notifSection(page).getByRole('checkbox', { name: 'Alpha, bot chat' });
    await expect(alphaBotChat).toBeVisible({ timeout: 15_000 });
    await expect(alphaBotChat).toBeChecked();

    await alphaBotChat.click();
    await expect(alphaBotChat).not.toBeChecked({ timeout: 15_000 });

    await expect
      .poll(async () => {
        const resp = await fetch(`${daemon!.url}/v1/settings`, { headers: authHeaders });
        const body = (await resp.json()) as {
          bots: Record<string, { bot_chat: boolean; sessions: boolean }>;
        };
        return body.bots.alpha?.bot_chat;
      })
      .toBe(false);

    // 2. Mac's presence reaches the daemon (`others_active: true` seen by a second probe device).
    await page.keyboard.press('Escape');
    await expect(settings(page)).toHaveCount(0);
    await botRow(page, 'Alpha').click();

    await expect
      .poll(async () => {
        const resp = await fetch(`${daemon!.url}/v1/presence/${PROBE_DEVICE}`, {
          method: 'PUT',
          headers: authHeaders,
          body: JSON.stringify({ app: 'phone', active: false, open: null }),
        });
        const body = (await resp.json()) as { others_active: boolean };
        return body.others_active;
      })
      .toBe(true);

    // 3. Window loses focus -> Mac reports inactive -> approval on the rig gives one notification
    //    call; answering it on the rig removes it.
    await page.evaluate(() => {
      Object.defineProperty(document, 'hasFocus', { value: () => false, configurable: true });
      window.dispatchEvent(new Event('blur'));
    });

    await expect
      .poll(async () => {
        const resp = await fetch(`${daemon!.url}/v1/presence/${PROBE_DEVICE}`, {
          method: 'PUT',
          headers: authHeaders,
          body: JSON.stringify({ app: 'phone', active: false, open: null }),
        });
        const body = (await resp.json()) as { others_active: boolean };
        return body.others_active;
      })
      .toBe(false);

    const opened = await driver.step<{ session: string; prompt_id: string }>('open-approval');
    const sid = opened.session;

    await expect
      .poll(
        async () =>
          (await notifCalls(page)).filter((c) => c.op === 'show' && c.conversationId === sid),
        { timeout: 30_000 },
      )
      .toHaveLength(1);
    const shown = (await notifCalls(page)).find(
      (c) => c.op === 'show' && c.conversationId === sid,
    )!;
    expect(shown.title).toBe('Alpha wants approval');
    expect(shown.alert).toBe(true);

    await driver.step('answer-approval');

    await expect
      .poll(
        async () =>
          (await notifCalls(page)).some((c) => c.op === 'remove' && c.conversationId === sid),
        { timeout: 30_000 },
      )
      .toBe(true);
  } finally {
    await driver?.stop();
    await bridge?.stop();
    await daemon?.stop();
    await relay?.stop();
    try {
      execFileSync('just', ['rig-down', rigName], { cwd: ROOT, stdio: 'ignore' });
    } catch {
      // rig may not have started
    }
  }
});
