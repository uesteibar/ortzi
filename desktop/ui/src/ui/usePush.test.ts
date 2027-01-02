// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Notice } from '../core/types';
import type { DesktopNotifier, NotificationPermission, ShowNotification } from '../desktop/notifications';
import { ensureDeviceId, setPrefs } from './prefs';
import { handleDesktopNotice, notificationPermission } from './usePush';

function fakeNotifier(initial: NotificationPermission = 'granted') {
  let perm: NotificationPermission = initial;
  let nextReq: NotificationPermission = 'granted';
  const calls: {
    shown: ShowNotification[];
    removed: string[];
    requested: number;
  } = { shown: [], removed: [], requested: 0 };

  const notifier: DesktopNotifier = {
    permission: async () => perm,
    requestPermission: async () => {
      calls.requested += 1;
      perm = nextReq;
      return perm;
    },
    show: async (notice) => {
      calls.shown.push(notice);
    },
    remove: async (conversationId) => {
      calls.removed.push(conversationId);
    },
    openSettings: async () => {},
    onOpen: async () => () => {},
  };

  return {
    notifier,
    calls,
    setPerm: (p: NotificationPermission) => {
      perm = p;
    },
    setNextReq: (p: NotificationPermission) => {
      nextReq = p;
    },
  };
}

const sampleShow = (overrides: Partial<Extract<Notice, { type: 'show' }>> = {}): Notice => ({
  type: 'show',
  conversationId: 's_1',
  botId: 'alpha',
  kind: 'approval',
  title: 'Alpha wants approval',
  subtitle: 'Atlas notes',
  text: 'recursive delete: rm -rf ./x',
  count: 1,
  alert: true,
  replace: false,
  atMs: 1000,
  ...overrides,
});

describe('handleDesktopNotice & device id', () => {
  beforeEach(() => {
    localStorage.clear();
    setPrefs(() => ({
      pushDeviceId: undefined,
      notificationsOnMac: true,
      pushAddress: '',
    }));
    notificationPermission.set('prompt');
  });

  it('creates a stable UUID device id once and reuses it', () => {
    const first = ensureDeviceId();
    expect(first).toMatch(/^[0-9a-f-]{36}$/i);
    expect(ensureDeviceId()).toBe(first);
  });

  it('asks for permission the first time a notice would show, then mirrors show and remove', async () => {
    const fake = fakeNotifier('prompt');
    fake.setNextReq('granted');

    await handleDesktopNotice(sampleShow(), fake.notifier);
    expect(fake.calls.requested).toBe(1);
    expect(notificationPermission.get()).toBe('granted');
    expect(fake.calls.shown).toEqual([
      {
        conversationId: 's_1',
        title: 'Alpha wants approval',
        body: 'recursive delete: rm -rf ./x',
        alert: true,
      },
    ]);

    // Subsequent show does not ask again and passes alert=false on silent replacement.
    await handleDesktopNotice(sampleShow({ alert: false, replace: true }), fake.notifier);
    expect(fake.calls.requested).toBe(1);
    expect(fake.calls.shown).toHaveLength(2);
    expect(fake.calls.shown[1]!.alert).toBe(false);

    // Remove forwards to notifier.remove.
    await handleDesktopNotice({ type: 'remove', conversationId: 's_1' }, fake.notifier);
    expect(fake.calls.removed).toEqual(['s_1']);
  });

  it('shows nothing when On this Mac is off or when macOS refuses permission', async () => {
    const fake = fakeNotifier('granted');
    setPrefs(() => ({ notificationsOnMac: false }));
    await handleDesktopNotice(sampleShow(), fake.notifier);
    expect(fake.calls.shown).toEqual([]);
    expect(fake.calls.requested).toBe(0);

    setPrefs(() => ({ notificationsOnMac: true }));
    fake.setPerm('prompt');
    fake.setNextReq('denied');
    await handleDesktopNotice(sampleShow(), fake.notifier);
    expect(fake.calls.requested).toBe(1);
    expect(notificationPermission.get()).toBe('denied');
    expect(fake.calls.shown).toEqual([]);
    void vi;
  });
});
