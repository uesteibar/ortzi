import { Fragment, useEffect, useState } from 'react';
import { useCore, useCoreStore } from '../core';
import { dragStrip } from '../frame';
import { HeadSign } from '../ReturnSign';
import { ChatHead } from './ChatHead';
import { ConnectionLine } from './ConnectionLine';
import { DraftPane } from './DraftPane';
import { closeFind, find } from './find';
import { FindBar } from './FindBar';
import { Foot } from './Foot';
import { Transcript } from './Transcript';

/** Most conversations arrive within this, and then nothing says that one was waited for. */
const SOON_MS = 300;
const LOADING = 'Loading…';
/** While the gateway is away, nothing is on its way. */
const WAITS = 'This chat opens when the gateway answers.';

/** True once `id` has been waited for longer than a moment. */
function useLate(id: string | null): boolean {
  const [late, setLate] = useState<string | null>(null);
  useEffect(() => {
    if (id === null) return;
    const timer = setTimeout(() => setLate(id), SOON_MS);
    return () => {
      clearTimeout(timer);
      setLate(null);
    };
  }, [id]);
  return id !== null && late === id;
}

/** The conversation on screen stays for a moment while the next one is on its way. */
export function ChatPane() {
  const id = useCore((s) => s.conversation?.id);
  // Asked for and not here. The core sends a conversation once it has its history.
  const loading = useLate(useCore((s) => (s.openId === s.conversation?.id ? null : s.openId)));
  const drafting = useCore((s) => s.draft !== null);
  const offline = useCore((s) => s.roster?.connection?.state === 'offline');
  const store = useCoreStore();
  const openId = useCore((s) => s.openId);
  // The find is of one chat: it closes when he goes to another one, or to a draft.
  useEffect(() => {
    const now = find.get();
    if (now && now.conversationId !== openId) closeFind(store);
  }, [store, openId]);
  if (drafting) return <DraftPane />;
  if (loading) {
    return (
      <main className="main">
        <ConnectionLine />
        <header className="chead" {...dragStrip}>
          <div className="ctitle">
            <HeadSign />
          </div>
        </header>
        <div className="scroll">
          <div className="tr">
            <p className="blank" role="status">
              {offline ? WAITS : LOADING}
            </p>
          </div>
        </div>
      </main>
    );
  }
  return (
    <main className="main">
      <ConnectionLine />
      <ChatHead />
      <FindBar />
      {id !== undefined && (
        <Fragment key={id}>
          <Transcript />
          <Foot conversationId={id} />
        </Fragment>
      )}
    </main>
  );
}
