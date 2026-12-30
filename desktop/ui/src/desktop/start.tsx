// The app's window: Connect until there is a core to show, then the same UI as in a browser.
import { StrictMode, type ReactNode } from 'react';
import type { Root } from 'react-dom/client';
import { createCoreStore } from '../core/store';
import { tauriTransport } from '../core/tauriTransport';
import { App } from '../ui/App';
import { Connect } from '../ui/connect/Connect';
import { CoreContext } from '../ui/core';
import { followFullScreen } from '../ui/frame';
import { LeavingContext, type Leaving } from '../ui/leaving';
import { pinnedBots } from '../ui/prefs';
import { openLinksOutside } from './links';
import * as session from './session';

export async function startDesktop(root: Root) {
  openLinksOutside();
  followFullScreen();
  const render = (node: ReactNode) => root.render(<StrictMode>{node}</StrictMode>);

  function show({ mode, address, keychain }: session.Status) {
    if (mode === 'connect') {
      render(
        <Connect
          initialAddress={address ?? ''}
          keychain={keychain}
          onConnect={async (at, signIn) => show(await session.connect(at, signIn))}
          onDemo={async () => show(await session.demo())}
        />,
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
    render(
      <CoreContext.Provider value={createCoreStore(transport, pinnedBots)}>
        <LeavingContext.Provider value={leaving}>
          <App />
        </LeavingContext.Provider>
      </CoreContext.Provider>,
    );
  }

  show(await session.status());
}
