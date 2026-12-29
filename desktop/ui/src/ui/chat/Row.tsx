// One item of the transcript. It draws again only when its item changes.
import { Check, CornerDownRight } from 'lucide-react';
import { memo, useMemo } from 'react';
import type { Item } from '../../core/types';
import { clock } from '../format';
import { renderMarkdown } from './markdown';

const Reply = memo(function Reply({ markdown }: { markdown: string }) {
  const html = useMemo(() => renderMarkdown(markdown), [markdown]);
  return <div className="body" dangerouslySetInnerHTML={{ __html: html }} />;
});

/** His own words: only `code` is marked up, and line breaks are kept. */
function plain(text: string) {
  return text.split(/`([^`]+)`/g).map((part, i) => (i % 2 ? <code key={i}>{part}</code> : part));
}

const duration = (seconds: number) =>
  `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;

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
          <div className="bubble">
            {body.voiceSeconds !== null && (
              <span className="vsec">Voice note {duration(body.voiceSeconds)} · </span>
            )}
            {plain(body.text)}
          </div>
        </div>
      );
  }
});
