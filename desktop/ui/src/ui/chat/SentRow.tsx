// The row of what he sent and the core does not have yet: a voice note or a message with files.
// docs/design.md, "Voice note" and "Attached files".
import { useCoreStore } from '../core';
import type { Picked } from './attached';
import { SentFiles } from './FileViews';
import { NotSent } from './NotSent';
import { HIM, Speaker, VoiceBubble } from './Row';
import { sentList, type Sent } from './sent';
import { retrySent } from './sentNotes';
import { editHeld } from './unsent';

interface Props {
  note: Sent;
  /** Whose composer sent it: see `Composer`. */
  textKey: string;
  conversationId: string | null;
  /** It can not be sent now: a draft makes one session at a time. */
  held?: boolean;
}

export function SentRow({ note, textKey, conversationId, held }: Props) {
  const store = useCoreStore();
  const { id, reason } = note;
  const retry = () => void retrySent(store, textKey, conversationId, note);
  const drop = () => sentList.drop(textKey, id);

  return (
    <div className={`row me sent${reason === null ? ' pending' : ''}`}>
      <Speaker name={HIM} />
      {'files' in note ? (
        <div className="said">
          <SentFiles files={note.files} />
          {note.text && <div className="bubble">{note.text}</div>}
        </div>
      ) : (
        <VoiceBubble seconds={note.seconds} text={reason === null ? 'Transcribing…' : ''} />
      )}
      {reason !== null &&
        ('files' in note ? (
          <NotSent
            reason={reason}
            held={held}
            onSend={retry}
            onEdit={() =>
              void editHeld(store, textKey, note.text, note.files as Picked[]).then(
                (took) => void (took && drop()),
              )
            }
            onDiscard={drop}
          />
        ) : (
          <>
            <p className="sent-why">{reason}</p>
            <div className="sent-acts">
              <button type="button" className="qbtn" disabled={held} onClick={retry}>
                Try again
              </button>
              <button type="button" className="qbtn" onClick={drop}>
                Discard
              </button>
            </div>
          </>
        ))}
    </div>
  );
}
