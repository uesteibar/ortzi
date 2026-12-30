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
}

/** `session_connect` waits for `window.answerConnect()` when the address holds this. */
export const SLOW_HOST = 'slow.gateway.test';

export function installTauri(page: Page, app: FakeApp) {
  return page.addInitScript(
    ({ bridge, token: accepted, user, keychain, noBrowser, modelsLater, slow }) => {
      const KEY = 'fake.session';
      interface Kept {
        mode: 'connect' | 'demo' | 'gateway';
        address: string | null;
      }
      // Arguments and answers are whatever the command takes and gives.
      type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

      const read = (): Kept =>
        JSON.parse(sessionStorage.getItem(KEY) ?? '{"mode":"connect","address":null}') as Kept;
      const become = (kept: Kept) => {
        sessionStorage.setItem(KEY, JSON.stringify(kept));
        return { ...kept, keychain };
      };

      const callbacks = new Map<number, (event: Json) => void>();
      const listeners: number[] = [];
      const waiting = new Map<number, { done(result: Json): void; fail(error: Json): void }>();
      let lastId = 0;
      let socket: Promise<WebSocket> | null = null;
      let unlisted = !!modelsLater;
      let roster: Json = null;
      const emit = (payload: Json) => {
        for (const id of listeners) callbacks.get(id)!({ id, payload });
      };
      // The gateway's answer to its models: a roster, and drafts that name one.
      // The window goes into full screen or out of it, and says that its size changed.
      const resizers: number[] = [];
      let fullScreen = false;
      Object.assign(window, {
        listModels: () => {
          unlisted = false;
          emit(roster);
        },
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
        'plugin:event|listen': ({ event, handler }) => {
          (event === 'tauri://resize' ? resizers : listeners).push(handler);
          return handler;
        },
        'plugin:window|is_fullscreen': () => fullScreen,
        'plugin:event|unlisten': () => null,
        core_call: async ({ call }) => {
          const open = await core();
          lastId += 1;
          const id = lastId;
          open.send(JSON.stringify({ id, ...call }));
          const result = await new Promise<Json>((done, fail) => waiting.set(id, { done, fail }));
          if (unlisted && call.method === 'draft') {
            Object.assign(result.composer, { modelId: '', modelName: '' });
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
