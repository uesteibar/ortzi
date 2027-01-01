// The app's window: Connect until there is a core to show, then the same UI as in a browser.
import { listen } from '@tauri-apps/api/event';
import { StrictMode, type ReactNode } from 'react';
import type { Root } from 'react-dom/client';
import { createCoreStore } from '../core/store';
import { tauriTransport } from '../core/tauriTransport';
import { App } from '../ui/App';
import { Connect } from '../ui/connect/Connect';
import { CoreContext } from '../ui/core';
import { followFullScreen } from '../ui/frame';
import { LeavingContext, type Leaving } from '../ui/leaving';
import { draftHolds } from '../ui/newSession';
import { modelStore, pinnedBots } from '../ui/prefs';
import { settings, signedIn } from '../ui/screen';
import { SettingsPanel } from '../ui/Settings';
import { Updates } from '../ui/update/Updates';
import { startUpdates } from '../update/store';
import { watchUnsent } from '../update/unsent';
import { openLinksOutside } from './links';
import * as session from './session';
import { about, updater } from './updates';

/** "Settings…" in the app menu of macOS, as `desktop/app` names it. */
const SETTINGS_EVENT = 'open-settings';

export async function startDesktop(root: Root) {
  openLinksOutside();
  followFullScreen();
  void listen(SETTINGS_EVENT, () => settings.set(true));
  const render = (node: ReactNode) =>
    root.render(
      <StrictMode>
        {node}
        <Updates />
      </StrictMode>,
    );
  /** What a restart would lose, once there is a core. */
  let unsent = async () => false;

  function show({ mode, address, keychain }: session.Status) {
    if (mode === 'connect') {
      render(
        <>
          <Connect
            initialAddress={address ?? ''}
            keychain={keychain}
            onConnect={async (at, signIn) => {
              const status = await session.connect(at, signIn);
              signedIn.set(status.mode !== 'connect');
              show(status);
            }}
            onDemo={async () => {
              signedIn.set(true);
              show(await session.demo());
            }}
          />
          <SettingsPanel />
        </>,
      );
      return;
    }
    const transport = tauriTransport();
    const leaving: Leaving = {
      demo: mode === 'demo',
      address,
      async leave() {
        await session.leave();
        await transport.stop();
        // Nothing of the old core stays on screen or in memory.
        location.reload();
      },
    };
    const core = createCoreStore(transport, pinnedBots, modelStore, draftHolds);
    unsent = watchUnsent(core);
    render(
      <CoreContext.Provider value={core}>
        <LeavingContext.Provider value={leaving}>
          <App />
        </LeavingContext.Provider>
      </CoreContext.Provider>,
    );
  }

  show(await session.status());

  const app = await about();
  if (app.updates) startUpdates(updater, app.version, () => unsent());
}
