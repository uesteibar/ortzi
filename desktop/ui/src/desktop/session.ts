// What only the app can do: which core runs, and the gateway it keeps. The commands are in
// `desktop/app`.
import { invoke } from '@tauri-apps/api/core';
import type { SignIn } from '../ui/connect/Connect';

export interface Status {
  mode: 'connect' | 'demo' | 'gateway';
  /** The stored gateway address. */
  address: string | null;
  /** False where the token cannot be kept beyond this run. */
  keychain: boolean;
}

export const status = () => invoke<Status>('session_status');
/** Rejects with the message to show. */
export const connect = (address: string, signIn: SignIn) =>
  invoke<Status>('token' in signIn ? 'session_connect' : 'session_connect_password', {
    address,
    ...signIn,
  });
export const demo = () => invoke<Status>('session_demo');
/** Back to Connect. A gateway is forgotten. */
export const leave = () => invoke<Status>('session_leave');
