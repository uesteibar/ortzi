// What only the app can do: which core runs, and the gateway it keeps. The commands are in
// `desktop/app`.
import { invoke } from '@tauri-apps/api/core';

export interface Status {
  mode: 'connect' | 'demo' | 'gateway';
  /** The stored gateway address. */
  address: string | null;
  /** False where the token cannot be kept beyond this run. */
  keychain: boolean;
}

export const status = () => invoke<Status>('session_status');
/** Rejects with the message to show. */
export const connect = (address: string, token: string) =>
  invoke<Status>('session_connect', { address, token });
export const demo = () => invoke<Status>('session_demo');
/** Back to Connect. A gateway is forgotten. */
export const leave = () => invoke<Status>('session_leave');
