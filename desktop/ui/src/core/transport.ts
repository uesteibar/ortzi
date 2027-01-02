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
  /** What the app itself does with a file, whole when this ends. Rejects as `call` does. */
  file(act: FileAct, of: FileOf): Promise<void>;
  /** Gets a file that plays in the chat, and gives the address at which its player asks for it. The
   *  address is the app's own and names no path. Rejects as `call` does. */
  media(of: FileOf): Promise<string>;
  /** Gets a bot's HTML anew and locks it: the address of its own origin at which a frame loads it,
   *  and a digest that is the same for the same file. Rejects as `call` does. */
  widget(of: FileOf, theme: WidgetTheme, allowed: readonly string[]): Promise<Locked>;
}

/** How the chat looks, for a bot's HTML. */
export interface WidgetTheme {
  foreground: string;
  mutedForeground: string;
  accent: string;
  border: string;
  card: string;
  font: string;
  dark: boolean;
}

/** Where a frame loads a locked page. */
export interface Locked {
  url: string;
  digest: string;
}

/** Shows it in the system's app, or puts it in Downloads. */
export type FileAct = 'open' | 'save';

/** A file of a message. The page knows no path of it. */
export interface FileOf {
  conversationId: string;
  itemId: string;
  fileId: string;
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
