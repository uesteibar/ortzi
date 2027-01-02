// One item of the transcript. It draws again only when its item changes, or what he has open.
import { ChevronRight, CornerDownRight, Mic } from 'lucide-react';
import { Fragment, memo } from 'react';
import type { Item } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { clock, duration } from '../format';
import { splitAddresses } from './address';
import { CopyMessage, wordsOf } from './copy';
import { Failed } from './Failed';
import { MessageFiles } from './FileViews';
import { PageCard } from './Locked';
import { NotSent } from './NotSent';
import { PacedSaid, Said } from './Parts';
import { type Press, Worked } from './Steps';
import { Subagents } from './Subagents';
import { discard, edit, sendAgain } from './unsent';
import { Fold } from '../Fold';

/** A fenced block, with the empty lines around it: the block has space of its own. */
const FENCE = /\n*^```[^`\n]*\n([^]*?)\n?^```[ \t]*$\n*/gm;

/** His own words: only code and web addresses are marked up, and line breaks are kept. */
function plain(text: string) {
  return text.split(FENCE).map((part, i) =>
    i % 2 ? (
      <pre key={i}>
        <code>{part}</code>
      </pre>
    ) : (
      <Fragment key={i}>{inline(part)}</Fragment>
    ),
  );
}

function inline(text: string) {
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
export function VoiceBubble({ seconds, text }: { seconds: number; text: string }) {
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

/** Who says a row. Only a screen reader meets it, and no copy takes it. */
export function Speaker({ name }: { name: string }) {
  return <span className="unseen unsaid">{`${name}: `}</span>;
}

/** The speaker of what he sent. */
export const HIM = 'You';

interface Props {
  item: Item;
  /** The messages from other bots, the answers of commands, the groups, the subagents and the
   *  steps that he has open. */
  opened: ReadonlySet<string>;
  toggle(id: string, within?: Item, keepsEnd?: boolean): void;
  press: Press;
}

export const Row = memo(function Row({ item, opened, toggle, press }: Props) {
  const { body, timeMs } = item;
  const open = opened.has(item.id);
  const botName = useCore((s) => s.conversation!.botName);
  const conversationId = useCore((s) => s.conversation!.id);
  const store = useCoreStore();
  const time = <time>{clock(timeMs)}</time>;
  const copy = wordsOf(item) ? <CopyMessage item={item} /> : null;
  switch (body.type) {
    case 'reply': {
      const reply = (
        <div className="row bot">
          <Speaker name={botName} />
          <PacedSaid item={item} body={body} />
          <span className="at">
            {copy}
            {time}
          </span>
        </div>
      );
      if (!body.to) return reply;
      return (
        <div className="answer">
          <p className="replied">Replied to {body.to}</p>
          {reply}
        </div>
      );
    }
    case 'peer':
      return (
        <div className="peer">
          <button
            type="button"
            className="peer-line"
            aria-expanded={open}
            onClick={() => toggle(item.id)}
          >
            Message from {body.from}
            <ChevronRight size={13} />
          </button>
          <Fold open={open} className="peer-body">
            <Said itemId={item.id} body={body} />
          </Fold>
        </div>
      );
    case 'ran':
      return (
        <div className="peer">
          <button
            type="button"
            className="peer-line"
            aria-expanded={open}
            // With no answer yet there is nothing to open.
            onClick={() => body.markdown && toggle(item.id)}
          >
            <span className="cut">
              <b className="ran">{body.command}</b> {body.line}
            </span>
            <ChevronRight size={13} />
          </button>
          <Fold open={open} className="peer-body">
            <Said itemId={item.id} body={body} />
          </Fold>
        </div>
      );
    case 'page':
      return (
        <div className="row bot">
          <Speaker name={botName} />
          <div className="parts">
            <PageCard itemId={item.id} page={body.page} />
          </div>
          <span className="at">{time}</span>
        </div>
      );
    case 'subagents':
      return <Subagents item={item} body={body} opened={opened} toggle={toggle} />;
    case 'worked':
      return <Worked body={body} opened={opened} press={press} />;
    case 'failed':
      return <Failed body={body} open={open} toggle={() => toggle(item.id, undefined, true)} />;
    case 'receipt':
      return (
        <div className="row receipt">
          <span>
            {body.text} · {clock(timeMs)}
          </span>
        </div>
      );
    case 'user': {
      // A message of files only has no bubble.
      const words =
        body.voiceSeconds !== null ? (
          <VoiceBubble seconds={body.voiceSeconds} text={body.text} />
        ) : (
          (body.text || !body.files.length) && <div className="bubble">{plain(body.text)}</div>
        );
      const row = (
        <div className={`row me${body.steer ? ' steer' : ''}`}>
          <Speaker name={HIM} />
          <span className="at">
            {time}
            {copy}
          </span>
          {body.steer || body.files.length ? (
            <div className="said">
              {body.steer && (
                <span className="smark">
                  <CornerDownRight size={13} />
                  Steer
                </span>
              )}
              <MessageFiles itemId={item.id} files={body.files} />
              {words}
            </div>
          ) : (
            words
          )}
        </div>
      );
      if (!body.notSent) return row;
      return (
        <div className="unsent">
          {row}
          <NotSent
            reason={body.notSent.reason}
            onSend={() => void sendAgain(store, conversationId, item.id)}
            onEdit={
              body.files.length ? () => void edit(store, conversationId, item.id) : undefined
            }
            onDiscard={() => void discard(store, conversationId, item.id)}
          />
        </div>
      );
    }
  }
});
