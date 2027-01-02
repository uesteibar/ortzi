// The dev bridge of docs/seam.md (`ortzi serve`).
import {
  CoreError,
  reasonOf,
  type CoreHandlers,
  type CoreTransport,
  type Failure,
  type FileAct,
  type FileOf,
  type Locked,
  type WidgetTheme,
} from './transport';
import type { Call, Push } from './types';

/** The bridge stands in for the desktop app: see `cli/src/serve.rs`. */
const FILE_METHODS = { open: 'openFile', save: 'saveFile' } as const;
type FileCall =
  | { method: (typeof FILE_METHODS)[FileAct] | typeof MEDIA_METHOD; params: FileOf }
  | {
      method: typeof WIDGET_METHOD;
      params: FileOf & { theme: WidgetTheme; allowed: readonly string[] };
    };
const MEDIA_METHOD = 'mediaFile';
const WIDGET_METHOD = 'widgetPage';

const RETRY_MS = 1000;
const OFFLINE = 'No connection to the core';

interface Waiting {
  resolve: (result: unknown) => void;
  reject: (error: CoreError) => void;
}

type Response = { id: number; result?: unknown; error?: Failure };

export function webSocketTransport(url: string): CoreTransport {
  const waiting = new Map<number, Waiting>();
  let socket: WebSocket | null = null;
  let lastId = 0;

  function connect(handlers: CoreHandlers) {
    const next = new WebSocket(url);
    next.onopen = () => {
      socket = next;
      handlers.connected();
    };
    next.onmessage = (event: MessageEvent<string>) => {
      const message = JSON.parse(event.data) as Push | Response;
      if ('event' in message) {
        handlers.push(message);
        return;
      }
      const call = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) call?.reject(new CoreError(reasonOf(message.error)));
      else call?.resolve(message.result);
    };
    next.onclose = () => {
      socket = null;
      for (const call of waiting.values()) call.reject(new CoreError(OFFLINE));
      waiting.clear();
      handlers.disconnected();
      setTimeout(() => connect(handlers), RETRY_MS);
    };
  }

  function ask(request: Call | FileCall): Promise<unknown> {
    if (!socket) return Promise.reject(new CoreError(OFFLINE));
    lastId += 1;
    const id = lastId;
    socket.send(JSON.stringify({ id, ...request }));
    return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
  }

  return {
    start: connect,
    call: ask,
    file: async (act, params) => void (await ask({ method: FILE_METHODS[act], params })),
    media: async (params) => ((await ask({ method: MEDIA_METHOD, params })) as { url: string }).url,
    widget: async (of, theme, allowed) =>
      (await ask({ method: WIDGET_METHOD, params: { ...of, theme, allowed } })) as Locked,
  };
}
