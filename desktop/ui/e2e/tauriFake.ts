// A stand-in for the app's side of Tauri's IPC, inside the page: the session commands of
// `desktop/app`, and behind `core_call` a dev bridge. The real commands are tested in Rust.
import type { Page } from '@playwright/test';

export interface FakeApp {
  bridge: string;
  /** The one token that the pretend gateway takes. */
  token: string;
  /** The one username and password that it takes. */
  user?: { username: string; password: string };
  keychain: boolean;
  /** The system has nothing to show a web page with, and `open_link` says this. */
  noBrowser?: string;
  /** A gateway that has not listed its models: drafts name none until `window.listModels()`. */
  modelsLater?: boolean;
  /** A release build: its version, and the release that its updater finds. */
  release?: { version: string; offer?: FakeOffer };
  /** Initial macOS notification permission state (default `'granted'`). */
  notificationPermission?: 'granted' | 'denied' | 'prompt';
  /** Start directly in demo or gateway mode instead of the Connect screen. */
  startMode?: { mode: 'demo' | 'gateway'; address: string | null };
  /** Optional bot display name overrides in PushSettingsView responses (e.g. long name test). */
  renameBotInSettings?: Record<string, string>;
}

export interface FakeOffer {
  version: string;
  releases: { version: string; date: string; changes: { title: string; text: string }[] }[];
}

/** `session_connect` waits for `window.answerConnect()` when the address holds this. */
export const SLOW_HOST = 'slow.gateway.test';

export function installTauri(page: Page, app: FakeApp) {
  return page.addInitScript(
    ({
      bridge,
      token: accepted,
      user,
      keychain,
      noBrowser,
      modelsLater,
      release,
      notificationPermission,
      startMode,
      renameBotInSettings,
      slow,
    }) => {
      const KEY = 'fake.session';
      interface Kept {
        mode: 'connect' | 'demo' | 'gateway';
        address: string | null;
      }
      // Arguments and answers are whatever the command takes and gives.
      type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

      const read = (): Kept =>
        JSON.parse(
          sessionStorage.getItem(KEY) ??
            JSON.stringify(startMode ?? { mode: 'connect', address: null }),
        ) as Kept;
      const become = (kept: Kept) => {
        sessionStorage.setItem(KEY, JSON.stringify(kept));
        return { ...kept, keychain };
      };

      const callbacks = new Map<number, (event: Json) => void>();
      // By the name of the event. `core` is what `core_call`'s side says.
      const listeners = new Map<string, number[]>();
      const CORE = 'core';
      const waiting = new Map<number, { done(result: Json): void; fail(error: Json): void }>();
      let lastId = 0;
      let socket: Promise<WebSocket> | null = null;
      let unlisted = !!modelsLater;
      let roster: Json = null;
      const emit = (payload: Json, event = CORE) => {
        for (const id of listeners.get(event) ?? []) callbacks.get(id)!({ id, payload });
      };
      // The updater: what it finds, and the install that the test ends.
      const updater = {
        offer: release?.offer ?? null,
        fails: null as string | null,
        checks: 0,
        installs: 0,
      };
      let failInstall: (reason: string) => void = () => {};
      // The gateway's answer to its models: a roster, and drafts that name one.
      // The window goes into full screen or out of it, and says that its size changed.
      const resizers: number[] = [];
      let fullScreen = false;
      const shownNotifications = new Set<string>();
      const notifications = {
        permission: (notificationPermission ?? 'granted') as 'granted' | 'denied' | 'prompt',
        nextRequestPermission: 'granted' as 'granted' | 'denied',
        calls: [] as Json[],
        setPermission(next: 'granted' | 'denied' | 'prompt') {
          notifications.permission = next;
        },
        click(conversationId: string) {
          notifications.calls.push({ op: 'click', conversationId });
          emit(conversationId, 'open-notification');
        },
      };
      const coreCalls: { method: string; params: Json }[] = [];
      Object.assign(window, {
        listModels: () => {
          unlisted = false;
          emit(roster);
        },
        updater,
        notifications,
        coreCalls,
        publish: (offer: Json) => {
          updater.offer = offer;
        },
        chooseCheckForUpdates: () => emit(null, 'check-updates'),
        chooseSettings: () => emit(null, 'open-settings'),
        downloaded: (percent: number) => emit(percent, 'update-progress'),
        failInstall: (reason: string) => failInstall(reason),
        setFullScreen: (on: boolean) => {
          fullScreen = on;
          const payload = { width: innerWidth, height: innerHeight };
          for (const id of resizers) callbacks.get(id)!({ id, payload });
        },
      });

      const core = () =>
        (socket ??= new Promise((opened) => {
          const next = new WebSocket(bridge);
          next.onopen = () => opened(next);
          next.onmessage = (event: MessageEvent<string>) => {
            const message = JSON.parse(event.data) as Json;
            if ('event' in message) {
              if (message.event === 'roster') roster = message;
              emit(message);
              return;
            }
            const call = waiting.get(message.id);
            waiting.delete(message.id);
            if (message.error) call!.fail(message.error);
            else call!.done(message.result);
          };
        }));

      const ask = async (call: Json) => {
        const open = await core();
        lastId += 1;
        const id = lastId;
        open.send(JSON.stringify({ id, ...call }));
        return new Promise<Json>((done, fail) => waiting.set(id, { done, fail }));
      };

      const commands: Record<string, (args: Json) => unknown> = {
        session_status: () => ({ ...read(), keychain }),
        session_connect: async ({ address, token }) => {
          if (address.includes(slow)) {
            await new Promise<void>((answer) => Object.assign(window, { answerConnect: answer }));
          }
          if (!/^https?:\/\/./.test(address)) {
            throw 'A gateway needs an http or https address and a token';
          }
          // A test names another way for the gateway to fail, as the core words it.
          const { connectFailure } = window as { connectFailure?: string };
          if (connectFailure) throw connectFailure;
          if (token !== accepted) throw 'The gateway refused the token';
          return become({ mode: 'gateway', address });
        },
        session_connect_password: ({ address, username, password }) => {
          if (!user || username !== user.username || password !== user.password) {
            throw 'The gateway refused the username or the password';
          }
          return become({ mode: 'gateway', address });
        },
        session_demo: () => become({ mode: 'demo', address: read().address }),
        session_leave: () => {
          const { leaveFailure } = window as { leaveFailure?: string };
          if (leaveFailure) throw leaveFailure;
          const { mode, address } = read();
          return become({ mode: 'connect', address: mode === 'gateway' ? null : address });
        },
        // What the app would show in the system's browser is kept for the test to read.
        open_link: ({ url }) => {
          if (noBrowser) throw noBrowser;
          const kept = window as { opened?: string[] };
          (kept.opened ??= []).push(url);
          return null;
        },
        app_about: () => ({ version: release?.version ?? '0.2.0', updates: !!release }),
        update_check: () => {
          updater.checks += 1;
          if (updater.fails) throw updater.fails;
          return updater.offer;
        },
        // It ends only when the test says so: a success restarts the app.
        update_install: () => {
          updater.installs += 1;
          return new Promise((_done, fail) => (failInstall = fail));
        },
        'plugin:event|listen': ({ event, handler }) => {
          if (event === 'tauri://resize') resizers.push(handler);
          else {
            const own = /^(check|update|open)-/.test(event);
            const name = own ? event : CORE;
            listeners.set(name, [...(listeners.get(name) ?? []), handler]);
          }
          return handler;
        },
        'plugin:window|is_fullscreen': () => fullScreen,
        'plugin:event|unlisten': () => null,
        // The dev bridge stands in for what the app does with a file.
        open_file: (of) => ask({ method: 'openFile', params: of }),
        save_file: (of) => ask({ method: 'saveFile', params: of }),
        notification_permission: () => {
          notifications.calls.push({ op: 'permission' });
          return notifications.permission;
        },
        notification_request_permission: () => {
          notifications.permission = notifications.nextRequestPermission;
          notifications.calls.push({
            op: 'requestPermission',
            result: notifications.permission,
          });
          return notifications.permission;
        },
        notification_show: ({ conversationId, title, body, alert }) => {
          const replace = shownNotifications.has(conversationId);
          shownNotifications.add(conversationId);
          notifications.calls.push({
            op: replace ? 'replace' : 'show',
            conversationId,
            title,
            body,
            alert,
          });
          return null;
        },
        notification_remove: ({ conversationId }) => {
          shownNotifications.delete(conversationId);
          notifications.calls.push({ op: 'remove', conversationId });
          return null;
        },
        notification_open_settings: () => {
          notifications.calls.push({ op: 'openSettings' });
          return null;
        },
        core_call: async ({ call }) => {
          coreCalls.push({ method: call.method, params: call.params });
          const result = await ask(call);
          if (unlisted && call.method === 'draft') {
            Object.assign(result.composer, { modelId: '', modelName: '' });
          }
          if (
            renameBotInSettings &&
            (call.method === 'pushSettings' ||
              call.method === 'refreshPushSettings' ||
              call.method === 'setBotPushSetting') &&
            Array.isArray(result?.bots)
          ) {
            for (const bot of result.bots) {
              if (renameBotInSettings[bot.botId]) bot.name = renameBotInSettings[bot.botId];
            }
          }
          return result;
        },
      };

      Object.assign(window, {
        isTauri: true,
        __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
        __TAURI_INTERNALS__: {
          metadata: { currentWindow: { label: 'main' } },
          transformCallback(callback: (event: Json) => void) {
            lastId += 1;
            callbacks.set(lastId, callback);
            return lastId;
          },
          invoke: async (command: string, args: Json) => commands[command]!(args),
        },
      });
    },
    { ...app, slow: SLOW_HOST },
  );
}
