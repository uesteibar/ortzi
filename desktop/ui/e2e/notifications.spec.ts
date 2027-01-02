// Mac notifications & Settings Notifications section against the fixture core, with a stand-in
// for the Tauri notification plugin.
import { mkdirSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { botRow, bots, expect, test } from './harness';
import { installTauri, type FakeApp } from './tauriFake';

const SHOTS = process.env.ORTZI_PUSH_MAC_SHOTS;
const LONG_BOT = 'Household paperwork and taxes';

const settings = (page: Page) => page.getByRole('dialog', { name: 'Settings' });
const notifSection = (page: Page) => settings(page).getByRole('region', { name: 'Notifications' });
const mark = (page: Page) => bots(page).getByRole('button', { name: 'Ortzi' });
const main = (page: Page) => page.getByRole('main');
const field = (page: Page) => main(page).getByRole('textbox', { name: 'Message' });

interface NotifCall {
  op: 'permission' | 'requestPermission' | 'show' | 'replace' | 'remove' | 'openSettings' | 'click';
  conversationId?: string;
  title?: string;
  body?: string;
  alert?: boolean;
  result?: string;
}

const notifCalls = (page: Page) =>
  page.evaluate(
    () => (window as unknown as { notifications: { calls: NotifCall[] } }).notifications.calls,
  );

const coreCalls = (page: Page) =>
  page.evaluate(
    () =>
      (window as unknown as { coreCalls: { method: string; params: Record<string, unknown> }[] })
        .coreCalls,
  );

async function startApp(
  page: Page,
  site: string,
  core: string,
  options: Partial<FakeApp> = {},
) {
  await installTauri(page, {
    bridge: core,
    token: 'any',
    keychain: true,
    startMode: { mode: 'demo', address: null },
    ...options,
  });
  await page.goto(site);
  await expect(botRow(page, 'Orbit')).toBeVisible();
}

test('Notifications section matches demo layout with long bot name, no overflow, and toggles once', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await startApp(page, site, core, {
    notificationPermission: 'granted',
    renameBotInSettings: { vesta: LONG_BOT },
  });

  await mark(page).click();
  await expect(notifSection(page)).toBeVisible();

  // "On this Mac" checked by default, plus the fixture bot defaults matching the demo.
  const onMac = notifSection(page).getByRole('checkbox', { name: 'On this Mac' });
  await expect(onMac).toBeChecked();

  const sentinelChat = notifSection(page).getByRole('checkbox', { name: 'Sentinel, bot chat' });
  const sentinelSessions = notifSection(page).getByRole('checkbox', { name: 'Sentinel, sessions' });
  const ledgerChat = notifSection(page).getByRole('checkbox', { name: 'Ledger, bot chat' });
  const ledgerSessions = notifSection(page).getByRole('checkbox', { name: 'Ledger, sessions' });
  const longBotChat = notifSection(page).getByRole('checkbox', { name: `${LONG_BOT}, bot chat` });
  const longBotSessions = notifSection(page).getByRole('checkbox', { name: `${LONG_BOT}, sessions` });

  await expect(sentinelChat).not.toBeChecked();
  await expect(sentinelSessions).toBeChecked();
  await expect(ledgerChat).not.toBeChecked();
  await expect(ledgerSessions).not.toBeChecked();
  await expect(longBotChat).toBeChecked();
  await expect(longBotSessions).toBeChecked();

  // Measure layout boxes in the running UI against checks.html: dialog width, column cells,
  // long bot name single-line ellipsised, zero horizontal overflow.
  const measures = await page.evaluate((longName) => {
    const dlg = document.querySelector<HTMLElement>('.settings')!;
    const section = document.querySelector<HTMLElement>('section[aria-label="Notifications"]')!;
    const cols = [...section.querySelectorAll<HTMLElement>('.mcols .c')].map(
      (el) => el.getBoundingClientRect().width,
    );
    const longRow = [...section.querySelectorAll<HTMLElement>('.mb')].find((el) =>
      el.textContent?.includes(longName),
    )!;
    const longNm = longRow.querySelector<HTMLElement>('.nm')!;
    const cells = [...longRow.querySelectorAll<HTMLElement>('.mc')].map((el) => {
      const r = el.getBoundingClientRect();
      return { w: r.width, h: r.height, right: r.right };
    });
    const addr = section.querySelector<HTMLElement>('.minput')!.getBoundingClientRect();
    const dlgRect = dlg.getBoundingClientRect();
    return {
      dlgWidth: Math.round(dlgRect.width),
      dlgOverflowX: dlg.scrollWidth > dlg.clientWidth,
      sectionOverflowX: section.scrollWidth > section.clientWidth,
      colWidths: cols.map((w) => Math.round(w)),
      cellWidths: cells.map((c) => Math.round(c.w)),
      cellHeights: cells.map((c) => Math.round(c.h)),
      cellsInsideDialog: cells.every((c) => c.right <= dlgRect.right + 1),
      longNameLines: Math.round(longNm.getBoundingClientRect().height),
      addrWidth: Math.round(addr.width),
      addrHeight: Math.round(addr.height),
    };
  }, LONG_BOT);

  expect(measures.dlgWidth).toBe(480);
  expect(measures.dlgOverflowX).toBe(false);
  expect(measures.sectionOverflowX).toBe(false);
  expect(measures.colWidths).toEqual([68, 68]);
  expect(measures.cellWidths).toEqual([68, 68]);
  expect(measures.cellHeights).toEqual([40, 40]);
  expect(measures.cellsInsideDialog).toBe(true);
  // Single line at 13.5px (not wrapped onto two lines).
  expect(measures.longNameLines).toBeLessThanOrEqual(22);
  expect(measures.addrWidth).toBe(236);
  expect(measures.addrHeight).toBe(32);

  if (SHOTS) {
    mkdirSync(SHOTS, { recursive: true });
    await page.locator('.settings-in').evaluate((el) => {
      const sec = el.querySelector<HTMLElement>('section[aria-label="Notifications"]');
      if (sec) el.scrollTop = sec.offsetTop - 8;
    });
    await page.screenshot({ path: `${SHOTS}/settings-notifications-allowed.png`, animations: 'disabled' });
  }

  // Pressing a checkbox calls setBotPushSetting exactly once and updates its checked state.
  const before = (await coreCalls(page)).filter((c) => c.method === 'setBotPushSetting').length;
  await sentinelChat.click();
  await expect(sentinelChat).toBeChecked();
  const patches = (await coreCalls(page)).filter((c) => c.method === 'setBotPushSetting');
  expect(patches).toHaveLength(before + 1);
  expect(patches.at(-1)!.params).toEqual({
    botId: 'sentinel',
    switch: 'botChat',
    enabled: true,
  });

  // Foot note and push address field are present.
  await expect(notifSection(page)).toContainText(
    'Bot chat: replies, approvals and questions in its own chat.',
  );
  await expect(notifSection(page).getByLabel('Push address')).toBeVisible();
});

test('Refused macOS permission shows Open System Settings and invokes it on press', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await startApp(page, site, core, {
    notificationPermission: 'denied',
    renameBotInSettings: { vesta: LONG_BOT },
  });

  await mark(page).click();
  await expect(notifSection(page)).toContainText('macOS blocks Ortzi’s notifications');
  const openBtn = notifSection(page).getByRole('button', { name: 'Open System Settings' });
  await expect(openBtn).toBeVisible();

  if (SHOTS) {
    mkdirSync(SHOTS, { recursive: true });
    await page.locator('.settings-in').evaluate((el) => {
      const sec = el.querySelector<HTMLElement>('section[aria-label="Notifications"]');
      if (sec) el.scrollTop = sec.offsetTop - 8;
    });
    await page.screenshot({ path: `${SHOTS}/settings-notifications-refused.png`, animations: 'disabled' });
  }

  await openBtn.click();
  await expect
    .poll(async () => (await notifCalls(page)).filter((c) => c.op === 'openSettings').length)
    .toBe(1);
});

test('notifications log show, replace, remove, and click opens the conversation', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  await startApp(page, site, core, { notificationPermission: 'prompt' });

  // Wait for initial configurePush so baseline is established.
  await expect
    .poll(async () => (await coreCalls(page)).some((c) => c.method === 'configurePush'))
    .toBe(true);

  // Open Juno's bot chat, send a message, then blur the window BEFORE the reply finishes.
  await botRow(page, 'Juno').click();
  await expect(field(page)).toBeVisible();
  await field(page).fill('Hello Juno');
  await field(page).press('Enter');

  // Simulate window losing focus (behind another app): reportFront(false).
  await page.evaluate(() => {
    Object.defineProperty(document, 'hasFocus', { value: () => false, configurable: true });
    window.dispatchEvent(new Event('blur'));
  });

  // First finished reply asks macOS for permission once and logs a `show` with alert: true.
  await expect
    .poll(async () => (await notifCalls(page)).filter((c) => c.op === 'show'))
    .toHaveLength(1);
  const firstShow = (await notifCalls(page)).find((c) => c.op === 'show')!;
  expect(firstShow.conversationId).toBe('c_juno');
  expect(firstShow.title).toBe('Juno');
  expect(firstShow.alert).toBe(true);
  expect((await notifCalls(page)).filter((c) => c.op === 'requestPermission')).toHaveLength(1);

  // A second finished reply in Juno's bot chat within 2 minutes logs a silent `replace`.
  await page.evaluate(async () => {
    const tauri = (window as unknown as {
      __TAURI_INTERNALS__: { invoke(cmd: string, args: unknown): Promise<unknown> };
    }).__TAURI_INTERNALS__;
    await tauri.invoke('core_call', {
      call: { method: 'send', params: { conversationId: 'c_juno', text: 'Follow up' } },
    });
  });
  await expect
    .poll(async () => (await notifCalls(page)).filter((c) => c.op === 'replace'))
    .toHaveLength(1);
  const replaceCall = (await notifCalls(page)).find((c) => c.op === 'replace')!;
  expect(replaceCall.conversationId).toBe('c_juno');
  expect(replaceCall.alert).toBe(false);

  // Trigger an approval in another conversation (`s_keys` or `c_orbit`) while unfocused.
  await page.evaluate(async () => {
    const tauri = (window as unknown as {
      __TAURI_INTERNALS__: { invoke(cmd: string, args: unknown): Promise<unknown> };
    }).__TAURI_INTERNALS__;
    await tauri.invoke('core_call', {
      call: { method: 'send', params: { conversationId: 'c_orbit', text: 'ask edit' } },
    });
  });
  await expect
    .poll(async () =>
      (await notifCalls(page)).find((c) => c.op === 'show' && c.conversationId === 'c_orbit'),
    )
    .toMatchObject({
      op: 'show',
      conversationId: 'c_orbit',
      title: 'Orbit wants approval',
      alert: true,
    });

  // Clicking the Orbit notification brings focus back, opens Orbit's chat with the card docked,
  // and removes the notification!
  await page.evaluate(() => {
    Object.defineProperty(document, 'hasFocus', { value: () => true, configurable: true });
    window.dispatchEvent(new Event('focus'));
    (
      window as unknown as { notifications: { click(id: string): void } }
    ).notifications.click('c_orbit');
  });

  await expect(main(page).getByText('Orbit wants to edit a file')).toBeVisible();
  await expect
    .poll(async () =>
      (await notifCalls(page)).some((c) => c.op === 'remove' && c.conversationId === 'c_orbit'),
    )
    .toBe(true);
});
