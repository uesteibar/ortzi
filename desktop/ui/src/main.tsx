import { isTauri } from '@tauri-apps/api/core';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { createCoreStore } from './core/store';
import { webSocketTransport } from './core/webSocketTransport';
import { startDesktop } from './desktop/start';
import './styles/tokens.css';
import './styles/app.css';
import './styles/motion.css';
import { App } from './ui/App';
import { CoreContext } from './ui/core';
import { draftHolds } from './ui/newSession';
import { modelStore, pinnedBots } from './ui/prefs';
import { showTextSize } from './ui/textSize';

// The address of the core is configuration, never code.
const bridge =
  new URLSearchParams(location.search).get('bridge') ??
  (import.meta.env.VITE_ORTZI_BRIDGE as string | undefined);

const root = createRoot(document.getElementById('root')!);
showTextSize();

// Inside the app the core is in the same process. A browser has the dev bridge.
if (isTauri()) {
  void startDesktop(root);
} else if (bridge) {
  const store = createCoreStore(webSocketTransport(bridge), pinnedBots, modelStore, draftHolds);
  root.render(
    <StrictMode>
      <CoreContext.Provider value={store}>
        <App />
      </CoreContext.Provider>
    </StrictMode>,
  );
} else {
  root.render(
    <p className="nocore">
      No core address. Open the page with <code>?bridge=ws://host:port</code>, or set{' '}
      <code>VITE_ORTZI_BRIDGE</code>.
    </p>,
  );
}
