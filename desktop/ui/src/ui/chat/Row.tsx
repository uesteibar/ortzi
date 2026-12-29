// One item of the transcript. It draws again only when its item changes.
import { Check, CornerDownRight, Mic } from 'lucide-react';
import { Fragment, memo, useMemo } from 'react';
import type { Item } from '../../core/types';
import { clock, duration } from '../format';
import { splitAddresses } from './address';
import { renderMarkdown } from './markdown';

const Reply = memo(function Reply({ markdown }: { markdown: string }) {
  const html = useMemo(() => renderMarkdown(markdown), [markdown]);
  return <div className="body" dangerouslySetInnerHTML={{ __html: html }} />;
});

/** His own words: only `code` and web addresses are marked up, and line breaks are kept. */
function plain(text: string) {
  return text
    .split(/`([^`]+)`/g)
    .map((part, i) => (i % 2 ? <code key={i}>{part}</code> : <Fragment key={i}>{linked(part)}</Fragment>));
}

/** A link like one in a reply: the app opens it in the system's browser. */
function linked(text: string) {
  return splitAddresses(text).map((part, i) =>
    i % 2 ? (
      <a key={i} href={part} target="_blank" rel="noopener noreferrer">
        {part}
      </a>
    ) : (
      part
    ),
  );
}

/** The bars of a voice note, in px. A drawing: the core keeps the length and the words, no audio. */
const VOICE_BARS = [
  6, 11, 15, 9, 13, 17, 12, 7, 10, 16, 14, 8, 5, 9, 13, 18, 15, 10, 6, 12, 16, 11, 7, 9, 5, 4,
];

/** His voice note: how long it was, and what the gateway heard. */
function VoiceBubble({ seconds, text }: { seconds: number; text: string }) {
  const length = duration(seconds);
  return (
    <div className="bubble" role="group" aria-label={`Voice note, ${length}`}>
      <div className="vnote">
        <Mic size={14} />
        <span className="vbars" aria-hidden="true">
          {VOICE_BARS.map((height, i) => (
            <i key={i} style={{ height }} />
          ))}
        </span>
        <span className="vsec">{length}</span>
      </div>
      {plain(text)}
    </div>
  );
}

export const Row = memo(function Row({ item }: { item: Item }) {
  const { body, timeMs } = item;
  const at = <time className="at">{clock(timeMs)}</time>;
  switch (body.type) {
    case 'reply':
      return (
        <div className="row bot">
          <Reply markdown={body.markdown} />
          {at}
        </div>
      );
    case 'receipt':
      return (
        <div className="row receipt">
          <Check size={14} />
          <span>
            {body.text} · {clock(timeMs)}
          </span>
        </div>
      );
    case 'user':
      return (
        <div className={`row me${body.steer ? ' steer' : ''}`}>
          {at}
          {body.steer && (
            <span className="smark">
              <CornerDownRight size={13} />
              Steer
            </span>
          )}
          {body.voiceSeconds === null ? (
            <div className="bubble">{plain(body.text)}</div>
          ) : (
            <VoiceBubble seconds={body.voiceSeconds} text={body.text} />
          )}
        </div>
      );
  }
});
