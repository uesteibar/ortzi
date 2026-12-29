import { Fragment } from 'react';
import { useCore } from '../core';
import { ChatHead } from './ChatHead';
import { ConnectionLine } from './ConnectionLine';
import { DraftPane } from './DraftPane';
import { Foot } from './Foot';
import { Transcript } from './Transcript';

/** The conversation on screen stays until the next one has arrived. */
export function ChatPane() {
  const id = useCore((s) => s.conversation?.id);
  const drafting = useCore((s) => s.draft !== null);
  if (drafting) return <DraftPane />;
  return (
    <main className="main">
      <ConnectionLine />
      <ChatHead />
      {id !== undefined && (
        <Fragment key={id}>
          <Transcript />
          <Foot conversationId={id} />
        </Fragment>
      )}
    </main>
  );
}
