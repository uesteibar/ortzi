import type { Call, Push } from './types';

export interface CoreHandlers {
  push(push: Push): void;
  /** The link is up. The core behind it may be a new one. */
  connected(): void;
  disconnected(): void;
}

/** The one way to the core. Nothing above it knows how the core is reached. */
export interface CoreTransport {
  start(handlers: CoreHandlers): void;
  /** Rejects with a `CoreError` when the core refuses or cannot be reached. */
  call(call: Call): Promise<unknown>;
}

export class CoreError extends Error {}

/** How the core says why a call failed. A plain string is the link's own error. */
export type Failure =
  | string
  | { type: 'notFound'; id: string }
  | { type: 'refused' | 'invalid'; reason: string };

export function reasonOf(failure: Failure): string {
  if (typeof failure === 'string') return failure;
  return failure.type === 'notFound' ? `Not found: ${failure.id}` : failure.reason;
}
