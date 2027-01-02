// Presence facts, push configuration, and macOS notification mirroring for the desktop app.
// Nothing here blocks the UI: every call to the core or OS notification plugin is fire-and-forget.
import { useContext, useEffect, useRef } from 'react';
import type { CoreStore } from '../core/store';
import type { Notice } from '../core/types';
import {
  type DesktopNotifier,
  type NotificationPermission,
  tauriNotifier,
} from '../desktop/notifications';
import { useCore, useCoreStore } from './core';
import { LeavingContext } from './leaving';
import { ensureDeviceId, getPrefs, unfold, usePrefs } from './prefs';
import { placeOf } from './roster';
import { settings, value } from './screen';

/** Minimum interval between `reportInput` calls (at most once a second). */
export const INPUT_THROTTLE_MS = 1000;

/** Latest macOS notification permission state, shared between the mirror and Settings. */
export const notificationPermission = value<NotificationPermission>('prompt');

let activeNotifier: DesktopNotifier = tauriNotifier;

export function setDesktopNotifierForTest(notifier: DesktopNotifier) {
  activeNotifier = notifier;
}

export function getDesktopNotifier(): DesktopNotifier {
  return activeNotifier;
}

/** Handles one `Notice` push from the core against local prefs and OS permission. */
export async function handleDesktopNotice(
  notice: Notice,
  notifier: DesktopNotifier = activeNotifier,
): Promise<void> {
  if (notice.type === 'remove') {
    await notifier.remove(notice.conversationId).catch(() => {});
    return;
  }
  if (getPrefs().notificationsOnMac === false) return;

  let perm = await notifier.permission().catch(() => 'denied' as NotificationPermission);
  if (perm === 'prompt') {
    perm = await notifier.requestPermission().catch(() => 'denied' as NotificationPermission);
  }
  notificationPermission.set(perm);
  if (perm !== 'granted') return;

  await notifier
    .show({
      conversationId: notice.conversationId,
      title: notice.title,
      body: notice.text,
      alert: notice.alert,
    })
    .catch(() => {});
}

function openFromNotification(store: CoreStore, conversationId: string) {
  settings.set(false);
  const place = placeOf(store.getState().roster, conversationId);
  if (place) unfold(place.botId, place.projectId);
  store.open(conversationId);
}

const isWindowInFront = () => document.hasFocus() && document.visibilityState !== 'hidden';

/** Wires Mac push configuration, presence reporting, and notification mirroring while connected. */
export function usePush(notifier: DesktopNotifier = activeNotifier) {
  const leaving = useContext(LeavingContext);
  const store = useCoreStore();
  const reached = useCore((s) => s.roster !== null);
  const openId = useCore((s) => s.openId);
  const pushAddress = usePrefs((p) => p.pushAddress ?? '');
  const enabled = leaving !== null && reached;

  // Serialize notice deliveries so a remove never overtakes a show waiting on permission.
  const queueRef = useRef<Promise<void>>(Promise.resolve());

  // Configure push daemon URL + stable UUID device id, and refresh per-bot settings when set.
  useEffect(() => {
    if (!enabled) return;
    const daemonUrl = pushAddress.trim() || null;
    const deviceId = ensureDeviceId();
    void store
      .attempt({
        method: 'configurePush',
        params: { daemonUrl, deviceId, app: 'mac' },
      })
      .then(() => {
        void store.attempt({
          method: 'reportFront',
          params: { inFront: isWindowInFront() },
        });
        void store.attempt({
          method: 'reportOpen',
          params: { conversationId: store.getState().openId },
        });
        if (daemonUrl) {
          void store.attempt({ method: 'refreshPushSettings', params: {} });
        }
      });
  }, [enabled, pushAddress, store]);

  // Report front (focus + visibility) and throttled pointer/key input without blocking the UI.
  useEffect(() => {
    if (!enabled) return;
    let lastInputMs = 0;

    const tellFront = () => {
      const inFront = isWindowInFront();
      if (inFront) lastInputMs = 0;
      void store.attempt({ method: 'reportFront', params: { inFront } });
    };

    const tellInput = () => {
      const now = Date.now();
      if (now - lastInputMs < INPUT_THROTTLE_MS) return;
      lastInputMs = now;
      void store.attempt({ method: 'reportInput', params: {} });
    };

    window.addEventListener('focus', tellFront);
    window.addEventListener('blur', tellFront);
    document.addEventListener('visibilitychange', tellFront);
    window.addEventListener('pointerdown', tellInput, { capture: true, passive: true });
    window.addEventListener('keydown', tellInput, { capture: true, passive: true });

    return () => {
      window.removeEventListener('focus', tellFront);
      window.removeEventListener('blur', tellFront);
      document.removeEventListener('visibilitychange', tellFront);
      window.removeEventListener('pointerdown', tellInput, { capture: true });
      window.removeEventListener('keydown', tellInput, { capture: true });
    };
  }, [enabled, store]);

  // Report the conversation currently on screen.
  useEffect(() => {
    if (!enabled) return;
    void store.attempt({ method: 'reportOpen', params: { conversationId: openId } });
  }, [enabled, openId, store]);

  // Mirror core Notice pushes to macOS notifications and handle clicks.
  useEffect(() => {
    if (!enabled) return;
    void notifier
      .permission()
      .then((perm) => notificationPermission.set(perm))
      .catch(() => {});

    const unsubNotice = store.onNotice((notice) => {
      queueRef.current = queueRef.current.then(() => handleDesktopNotice(notice, notifier));
    });

    let alive = true;
    let unlisten: (() => void) | null = null;
    void notifier
      .onOpen((conversationId) => {
        if (alive) openFromNotification(store, conversationId);
      })
      .then((stop) => {
        if (alive) unlisten = stop;
        else stop();
      });

    return () => {
      alive = false;
      unsubNotice();
      unlisten?.();
    };
  }, [enabled, notifier, store]);
}
