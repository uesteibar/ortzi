// The updater of `desktop/app`, which only a release build has.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Offer, Updater } from '../update/store';

export interface About {
  version: string;
  /** This build looks for releases. */
  updates: boolean;
}

export const about = () => invoke<About>('app_about');

export const updater: Updater = {
  check: () => invoke<Offer | null>('update_check'),
  install: () => invoke('update_install'),
  onAsked: (ask) => void listen('check-updates', ask),
  onProgress: (show) =>
    void listen<number | null>('update-progress', ({ payload }) => show(payload)),
};
