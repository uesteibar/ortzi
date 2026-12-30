// The composer while it holds a voice note: recording, or stopped for him to send or discard.
import { ArrowUp, Trash2 } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
import { duration } from '../format';
import { BARS, type Take } from './voice';

/** The height of a bar of silence, as a part of the full one. */
const FLOOR = 0.07;

const LABEL: Record<Take['phase'], string> = {
  recording: 'Recording',
  waiting: 'Recorded',
};

interface Props {
  take: Take;
  /** It can not be sent now. */
  held: boolean;
  onDiscard(): void;
  onSend(): void;
}

export function Recording({ take, held, onDiscard, onSend }: Props) {
  const send = useRef<HTMLButtonElement>(null);

  // Enter sends, when the focus is not somewhere that he put it.
  useLayoutEffect(() => {
    const free = !document.activeElement || document.activeElement === document.body;
    if (free) send.current!.focus();
  }, [held]);

  const silent = BARS - take.levels.length;

  return (
    <div className="composer is-voice" role="group" aria-label="Voice note">
      <div className="vrow">
        <button
          type="button"
          className="ib"
          aria-label="Discard the voice note"
          title="Discard"
          onClick={onDiscard}
        >
          <Trash2 size={17} />
        </button>
        {take.phase === 'recording' && <i className="vdot" />}
        <span className="vtime" role="timer">
          {duration(take.seconds)}
        </span>
        <span className="vlabel">{LABEL[take.phase]}</span>
        <span className="grow" />
        <button
          ref={send}
          type="button"
          className="send"
          aria-label="Send the voice note"
          data-act="voice-send"
          title="Send the voice note"
          disabled={held}
          onClick={onSend}
        >
          <span className="send-c">
            <ArrowUp size={17} strokeWidth={2} />
          </span>
        </button>
      </div>
      <div className="wave" aria-hidden="true">
        {Array.from({ length: BARS }, (_, i) => (
          <i key={i} style={{ transform: `scaleY(${Math.max(FLOOR, take.levels[i - silent] ?? 0)})` }} />
        ))}
      </div>
    </div>
  );
}
