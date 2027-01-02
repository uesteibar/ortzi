// The desktop notification bridge to `desktop/app/src/notifications.rs`.
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type NotificationPermission = 'granted' | 'denied' | 'prompt';

export interface ShowNotification {
  conversationId: string;
  title: string;
  body: string;
  alert: boolean;
}

export interface DesktopNotifier {
  permission(): Promise<NotificationPermission>;
  requestPermission(): Promise<NotificationPermission>;
  show(notice: ShowNotification): Promise<void>;
  remove(conversationId: string): Promise<void>;
  openSettings(): Promise<void>;
  onOpen(handler: (conversationId: string) => void): Promise<() => void>;
}

const OPEN_NOTIFICATION_EVENT = 'open-notification';

export const tauriNotifier: DesktopNotifier = {
  permission: () =>
    isTauri()
      ? invoke<NotificationPermission>('notification_permission')
      : Promise.resolve('granted'),
  requestPermission: () =>
    isTauri()
      ? invoke<NotificationPermission>('notification_request_permission')
      : Promise.resolve('granted'),
  show: (notice) =>
    isTauri()
      ? invoke<void>('notification_show', {
          conversationId: notice.conversationId,
          title: notice.title,
          body: notice.body,
          alert: notice.alert,
        })
      : Promise.resolve(),
  remove: (conversationId) =>
    isTauri() ? invoke<void>('notification_remove', { conversationId }) : Promise.resolve(),
  openSettings: () =>
    isTauri() ? invoke<void>('notification_open_settings') : Promise.resolve(),
  onOpen: async (handler) => {
    if (!isTauri()) return () => {};
    return listen<string>(OPEN_NOTIFICATION_EVENT, ({ payload }) => handler(payload));
  },
};
