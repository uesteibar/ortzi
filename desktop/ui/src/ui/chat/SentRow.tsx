// The row of a voice note that he sent and the core does not have yet. docs/design.md, "Voice note".
import { useCoreStore } from '../core';
import { voiceRoute } from './sentNotes';
import { VoiceBubble } from './Row';
import { voiceNotes, type SentNote } from './voice';

interface Props {
  note: SentNote;
  /** Whose composer sent it: see `Composer`. */
  textKey: string;
  conversationId: string | null;
  /** It can not be sent now: a draft makes one session at a time. */
  held?: boolean;
}

export function SentRow({ note, textKey, conversationId, held }: Props) {
  const store = useCoreStore();
  const { id, seconds, reason } = note;
  const retry = () => {
    const { seen, give } = voiceRoute(store, conversationId);
    void voiceNotes.retry(textKey, id, seen, give);
  };

  return (
    <div className={`row me sent${reason === null ? ' pending' : ''}`}>
      <VoiceBubble seconds={seconds} text={reason === null ? 'Transcribing…' : ''} />
      {reason !== null && (
        <>
          <p className="sent-why">{reason}</p>
          <div className="sent-acts">
            <button type="button" className="qbtn" disabled={held} onClick={retry}>
              Try again
            </button>
            <button type="button" className="qbtn" onClick={() => voiceNotes.drop(textKey, id)}>
              Discard
            </button>
          </div>
        </>
      )}
    </div>
  );
}
