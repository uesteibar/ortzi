// The core in the app's own process, over Tauri's IPC: the JSON of docs/seam.md, one command for
// the calls and one event for the pushes.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { CoreError, reasonOf, type CoreTransport, type Failure } from './transport';
import type { Call, Push } from './types';

/** The names in `desktop/app`. */
const CALL_COMMAND = 'core_call';
const PUSH_EVENT = 'core-push';

export function tauriTransport(): CoreTransport & { stop(): Promise<void> } {
  let listening: Promise<UnlistenFn> | null = null;

  async function call(request: Call): Promise<unknown> {
    try {
      return await invoke(CALL_COMMAND, { call: request });
    } catch (failure) {
      throw new CoreError(reasonOf(failure as Failure));
    }
  }

  return {
    call,
    start(handlers) {
      listening = listen<Push>(PUSH_EVENT, (event) => handlers.push(event.payload));
      void listening.then(async () => {
        handlers.connected();
        // The core pushes a roster when it changes: the first one has to be asked for.
        const roster = await call({ method: 'roster', params: {} });
        handlers.push({ event: 'roster', payload: roster } as Push);
      });
    },
    /** The app keeps a listener when the page loads again, unless the page takes it away. */
    async stop() {
      (await listening)?.();
    },
  };
}
