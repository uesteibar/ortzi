// The core in the app's own process, over Tauri's IPC: the JSON of docs/seam.md, commands for the
// calls and one event for the pushes.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { CoreError, reasonOf, type CoreTransport, type Failure } from './transport';
import type { Call, Push } from './types';

/** The names in `desktop/app`. */
const CALL_COMMAND = 'core_call';
/** A voice note waits for the gateway: its command keeps off the window's thread. */
const VOICE_CALL_COMMAND = 'core_voice_call';
const PUSH_EVENT = 'core-push';

const carriesVoice = ({ params }: Call) => 'voice' in params && !!params.voice;

export function tauriTransport(): CoreTransport & { stop(): Promise<void> } {
  let listening: Promise<UnlistenFn> | null = null;

  async function call(request: Call): Promise<unknown> {
    try {
      const command = carriesVoice(request) ? VOICE_CALL_COMMAND : CALL_COMMAND;
      return await invoke(command, { call: request });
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
