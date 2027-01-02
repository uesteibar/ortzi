// The core in the app's own process, over Tauri's IPC: the JSON of docs/seam.md, commands for the
// calls and one event for the pushes.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { CoreError, reasonOf, type CoreTransport, type Failure, type FileAct, type Locked } from './transport';
import type { Call, Push } from './types';

/** The names in `desktop/app`. */
const CALL_COMMAND = 'core_call';
const FILE_COMMANDS: Record<FileAct, string> = { open: 'open_file', save: 'save_file' };
const PUSH_EVENT = 'core-push';
const MEDIA_COMMAND = 'media_file';
const WIDGET_COMMAND = 'widget_page';

export function tauriTransport(): CoreTransport & { stop(): Promise<void> } {
  let listening: Promise<UnlistenFn> | null = null;

  async function ask(command: string, params: Record<string, unknown>): Promise<unknown> {
    try {
      return await invoke(command, params);
    } catch (failure) {
      throw new CoreError(reasonOf(failure as Failure));
    }
  }
  const call = (request: Call) => ask(CALL_COMMAND, { call: request });

  return {
    call,
    file: async (act, of) => void (await ask(FILE_COMMANDS[act], { ...of })),
    media: async (of) => (await ask(MEDIA_COMMAND, { ...of })) as string,
    widget: async (of, theme, allowed) =>
      (await ask(WIDGET_COMMAND, { ...of, theme, allowed })) as Locked,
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
