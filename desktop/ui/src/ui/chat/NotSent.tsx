// The line under a message of his that did not go, and what he can do with it. docs/design.md,
// "A message that did not go".

interface Props {
  reason: string | null;
  /** It can not be sent now. */
  held?: boolean;
  onSend(): void;
  /** For a message with files. */
  onEdit?(): void;
  onDiscard(): void;
}

export function NotSent({ reason, held, onSend, onEdit, onDiscard }: Props) {
  return (
    <>
      <p className="sent-why">
        <span className="sent-bad">Not sent</span>
        {reason && ` · ${reason}`}
      </p>
      <div className="sent-acts">
        <button type="button" className="qbtn" disabled={held} onClick={onSend}>
          Send again
        </button>
        {onEdit && (
          <button type="button" className="qbtn" onClick={onEdit}>
            Edit
          </button>
        )}
        <button type="button" className="qbtn" onClick={onDiscard}>
          Discard
        </button>
      </div>
    </>
  );
}
