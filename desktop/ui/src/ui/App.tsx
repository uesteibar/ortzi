import { useEffect } from 'react';
import { ChatPane } from './chat/ChatPane';
import { useNoStrayDrops } from './chat/useFileDrop';
import { SessionsColumn } from './column/SessionsColumn';
import { useColumn } from './column/useColumn';
import { useCore, useCoreStore } from './core';
import { Finder } from './finder/Finder';
import { TopStrip } from './frame';
import { HelpSheet } from './HelpSheet';
import { getPrefs, setPrefs, usePrefs } from './prefs';
import { BotColumn } from './rail/BotColumn';
import { botOf } from './roster';
import { SettingsPanel } from './Settings';
import { Toast } from './Toast';
import { usePush } from './usePush';
import { useShortcuts } from './useShortcuts';
import { useWake } from './useWake';
import { Viewer } from './Viewer';
import { PageViewer } from './chat/Locked';

/** Puts a conversation on screen at the start, and remembers which one it is. */
function useOpenConversation() {
  const store = useCoreStore();
  const roster = useCore((s) => s.roster);
  const openId = useCore((s) => s.openId);
  const drafting = useCore((s) => s.draft !== null);
  useEffect(() => {
    if (!roster || drafting) return;
    if (openId !== null) {
      setPrefs(() => ({ lastId: openId }));
      return;
    }
    const last = getPrefs().lastId;
    const first = botOf(roster, last) ? last : roster.bots[0]?.chat.conversationId;
    if (first) store.open(first);
  }, [store, roster, openId, drafting]);
}

function Columns() {
  const bots = usePrefs((p) => p.bots);
  const side = usePrefs((p) => p.side);
  const { off } = useColumn();
  return (
    <div className={`app side-${side} bots-${bots}${off ? ' col2-off' : ''}`}>
      <BotColumn />
      <SessionsColumn />
      <ChatPane />
    </div>
  );
}

export function App() {
  useOpenConversation();
  useShortcuts();
  useNoStrayDrops();
  useWake();
  usePush();
  // Drawn when there is something to draw, so that no column slides in at the start. A core that
  // is away from its gateway may have no bot yet, and that has to be said.
  const ready = useCore((s) => s.openId !== null || s.draft !== null || !!s.roster?.connection);
  if (!ready) {
    return (
      <div className="app">
        <TopStrip className="winstrip" />
      </div>
    );
  }
  return (
    <>
      <Columns />
      <Finder />
      <HelpSheet />
      <Toast />
      <SettingsPanel />
      <Viewer />
      <PageViewer />
    </>
  );
}
