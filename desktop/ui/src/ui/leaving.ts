// What the UI can leave. Only the app provides it: in a browser the dev bridge decides the core.
import { createContext } from 'react';

export interface Leaving {
  demo: boolean;
  address: string | null;
  /** Rejects with the message to show. */
  leave(): Promise<void>;
}

export const LeavingContext = createContext<Leaving | null>(null);
