// Notifications section in Mac Settings: approved "Checkboxes in two columns" design
// (checks.html, Mac tab).
import { useContext, useEffect, useRef, useState } from 'react';
import type { PushSettingsView, PushStatus, PushSwitch } from '../core/types';
import { Avatar } from './Avatar';
import { useCoreStore } from './core';
import { type Leaving, LeavingContext } from './leaving';
import { ensureDeviceId, setPrefs, usePrefs } from './prefs';
import { getDesktopNotifier, notificationPermission } from './usePush';

const FOOT =
  'Bot chat: replies, approvals and questions in its own chat. Sessions: approvals and questions in its other sessions. The same on every device.';

function CheckMark() {
  return (
    <svg viewBox="0 0 12 12" aria-hidden="true">
      <path d="M2.5 6.3l2.3 2.3 4.7-4.9" />
    </svg>
  );
}

function CheckBoxVisual({ checked }: { checked: boolean }) {
  return (
    <span className="cb" data-on={checked ? '' : undefined} aria-hidden="true">
      <CheckMark />
    </span>
  );
}

export function NotificationsSection() {
  const leaving = useContext(LeavingContext);
  if (!leaving) return null;
  return <NotificationsBody leaving={leaving} />;
}

function NotificationsBody({ leaving }: { leaving: Leaving }) {
  const store = useCoreStore();
  const notifier = getDesktopNotifier();
  const permission = notificationPermission.use();
  const onThisMac = usePrefs((p) => p.notificationsOnMac !== false);
  const savedAddress = usePrefs((p) => p.pushAddress ?? '');

  const [view, setView] = useState<PushSettingsView | null>(null);
  const [loading, setLoading] = useState(false);
  const [draft, setDraft] = useState<string | null>(null);
  const [statusLine, setStatusLine] = useState<string | null>(null);
  const pendingRef = useRef<Set<string>>(new Set());
  const shownAddress = draft ?? savedAddress;

  useEffect(() => {
    let alive = true;
    void notifier
      .permission()
      .then((perm) => {
        if (alive) notificationPermission.set(perm);
      })
      .catch(() => {});

    const load = async () => {
      const cached = await store.attempt<PushSettingsView>({ method: 'pushSettings', params: {} });
      if (alive && 'result' in cached && cached.result.bots.length > 0) {
        setView(cached.result);
      }
      if (!leaving.demo && !savedAddress.trim()) {
        if (alive) setLoading(false);
        return;
      }
      if (alive) setLoading(true);
      const fresh = await store.attempt<PushSettingsView>({
        method: 'refreshPushSettings',
        params: {},
      });
      if (!alive) return;
      setLoading(false);
      if ('result' in fresh) setView(fresh.result);
      else setView({ bots: [], error: fresh.reason });
    };
    void load();
    return () => {
      alive = false;
    };
  }, [leaving, notifier, savedAddress, store]);

  const toggleOnThisMac = async () => {
    if (onThisMac) {
      setPrefs(() => ({ notificationsOnMac: false }));
      return;
    }
    let perm = await notifier.permission().catch(() => 'denied' as const);
    if (perm === 'prompt') {
      perm = await notifier.requestPermission().catch(() => 'denied' as const);
    }
    notificationPermission.set(perm);
    if (perm !== 'denied') {
      setPrefs(() => ({ notificationsOnMac: true }));
    }
  };

  const toggleBot = async (botId: string, sw: PushSwitch, enabled: boolean) => {
    const key = `${botId}:${sw}`;
    if (pendingRef.current.has(key)) return;
    pendingRef.current.add(key);
    try {
      const answer = await store.attempt<PushSettingsView>({
        method: 'setBotPushSetting',
        params: { botId, switch: sw, enabled },
      });
      if ('result' in answer) {
        setView(answer.result);
      }
    } finally {
      pendingRef.current.delete(key);
    }
  };

  const commitAddress = async (force = false) => {
    const trimmed = shownAddress.trim();
    if (!force && trimmed === savedAddress.trim()) {
      setDraft(null);
      return;
    }
    setDraft(null);
    setPrefs(() => ({ pushAddress: trimmed }));
    setStatusLine(null);

    const deviceId = ensureDeviceId();
    await store.attempt({
      method: 'configurePush',
      params: { daemonUrl: trimmed || null, deviceId, app: 'mac' },
    });

    if (!trimmed) {
      const cached = await store.attempt<PushSettingsView>({ method: 'pushSettings', params: {} });
      if ('result' in cached) setView(cached.result);
      return;
    }

    setLoading(true);
    const status = await store.attempt<PushStatus>({
      method: 'pushStatus',
      params: { daemonUrl: trimmed },
    });
    if ('reason' in status) {
      setStatusLine(status.reason);
    } else {
      setStatusLine(null);
    }
    const fresh = await store.attempt<PushSettingsView>({
      method: 'refreshPushSettings',
      params: {},
    });
    setLoading(false);
    if ('result' in fresh) setView(fresh.result);
    else setView({ bots: [], error: fresh.reason });
  };

  const bots = view?.bots ?? [];
  const loadError = view?.error ?? null;

  return (
    <section aria-label="Notifications">
      <h3>Notifications</h3>
      {permission === 'denied' ? (
        <div className="set-r">
          <div className="set-n">
            <span className="cut notif-refused">macOS blocks Ortzi’s notifications</span>
          </div>
          <button
            type="button"
            className="btn btn-s"
            onClick={() => void notifier.openSettings().catch(() => {})}
          >
            Open System Settings
          </button>
        </div>
      ) : (
        <div className="set-r notif-here" onClick={() => void toggleOnThisMac()}>
          <div className="set-n">
            <span className="cut">On this Mac</span>
            <small>While Ortzi is open and behind other windows</small>
          </div>
          <button
            type="button"
            className="cb-hit"
            role="checkbox"
            aria-checked={onThisMac}
            aria-label="On this Mac"
            onClick={(event) => {
              event.stopPropagation();
              void toggleOnThisMac();
            }}
          >
            <CheckBoxVisual checked={onThisMac} />
          </button>
        </div>
      )}

      {bots.length > 0 ? (
        <div className="notif-bots">
          <div className="mcols" aria-hidden="true">
            <span className="grow">Bots</span>
            <span className="c">Bot chat</span>
            <span className="c">Sessions</span>
          </div>
          {bots.map((bot) => (
            <div className="mb-wrap" key={bot.botId}>
              <div className="mb">
                <Avatar face={bot.face} size={22} />
                <span className="nm cut">{bot.name}</span>
                <div className="mb-cols">
                  <button
                    type="button"
                    className="mc"
                    role="checkbox"
                    aria-checked={bot.botChat}
                    aria-label={`${bot.name}, bot chat`}
                    onClick={() => void toggleBot(bot.botId, 'botChat', !bot.botChat)}
                  >
                    <CheckBoxVisual checked={bot.botChat} />
                  </button>
                  <button
                    type="button"
                    className="mc"
                    role="checkbox"
                    aria-checked={bot.sessions}
                    aria-label={`${bot.name}, sessions`}
                    onClick={() => void toggleBot(bot.botId, 'sessions', !bot.sessions)}
                  >
                    <CheckBoxVisual checked={bot.sessions} />
                  </button>
                </div>
              </div>
              {bot.error && (
                <p className="notif-err" role="alert">
                  {bot.error}
                </p>
              )}
            </div>
          ))}
        </div>
      ) : loading ? (
        <p className="mfoot">Loading…</p>
      ) : loadError ? (
        <p className="mfoot" role="alert">
          {loadError}
        </p>
      ) : (
        <p className="mfoot">Enter a push address below to load bot switches.</p>
      )}

      <p className="mfoot">{FOOT}</p>

      <div className="set-r">
        <div className="set-n">
          <span>Push address</span>
        </div>
        <input
          type="url"
          className="minput"
          aria-label="Push address"
          placeholder="http://…"
          value={shownAddress}
          onChange={(event) => setDraft(event.target.value)}
          onBlur={() => void commitAddress(false)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault();
              void commitAddress(true);
            }
          }}
        />
      </div>
      {statusLine && (
        <p className="mfoot" role="alert">
          {statusLine}
        </p>
      )}
    </section>
  );
}
