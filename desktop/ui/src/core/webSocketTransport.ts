// The dev bridge of docs/seam.md (`ortzi serve`).
import { CoreError, type CoreHandlers, type CoreTransport } from './transport';
import type { Call, Push } from './types';

const RETRY_MS = 1000;
const OFFLINE = 'No connection to the core';

interface Waiting {
  resolve: (result: unknown) => void;
  reject: (error: CoreError) => void;
}

type Failure = { type: 'notFound'; id: string } | { type: 'refused' | 'invalid'; reason: string };
type Response = { id: number; result?: unknown; error?: Failure };

const reasonOf = (failure: Failure) =>
  failure.type === 'notFound' ? `Not found: ${failure.id}` : failure.reason;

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

  return {
    start: connect,
    call(call: Call) {
      if (!socket) return Promise.reject(new CoreError(OFFLINE));
      lastId += 1;
      const id = lastId;
      socket.send(JSON.stringify({ id, ...call }));
      return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
    },
  };
}
