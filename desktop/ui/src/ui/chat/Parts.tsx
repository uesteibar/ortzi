// What a bot says: its words, with its pictures and files where it put them. The core cuts a text
// into these parts. docs/design.md, "Files and pictures in a message".
import { Image as ImageIcon } from 'lucide-react';
import {
  createContext,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type CSSProperties,
} from 'react';
import type { Reveal } from '../../core/reveals';
import type { FileRef, Item, Part } from '../../core/types';
import { useContent } from '../content';
import { useCore, useCoreStore } from '../core';
import { useReducedMotion } from '../motion';
import { viewer } from '../screen';
import { FileChip, Ring } from './FileChip';
import { Widget } from './Locked';
import { playsAs } from './playing';
import { Sound, Video } from './Players';
import { shownEnd, type Words as Text } from './markdown';
import { Reply } from './Reply';

/** The place of a picture whose size is not known yet: that of most screens. */
const PLACE = { width: 1600, height: 1000 };

/** The box of a picture, for the style sheet. */
export const boxOf = ({ width, height }: { width: number; height: number }) =>
  ({
    aspectRatio: `${width} / ${height}`,
    '--w': `${width}px`,
    '--r': width / height,
  }) as CSSProperties;

/** The pictures of a message that can be seen large, in their order. */
export const seen = (files: readonly FileRef[]) => files.filter((file) => file.image !== null);

/** Shows the pictures of a message over the whole window, from the one that he pressed. */
export function useViewer(itemId: string, pictures: readonly FileRef[]) {
  const conversationId = useCore((s) => s.conversation!.id);
  return (file: FileRef, from: HTMLElement) =>
    viewer.set({ conversationId, itemId, pictures, at: pictures.indexOf(file), from });
}

interface PictureProps {
  itemId: string;
  file: FileRef;
  show(file: FileRef, from: HTMLElement): void;
}

function Picture({ itemId, file, show }: PictureProps) {
  const { image, name } = file;
  const content = useContent(image?.id ?? null, file);
  /** The content that can not be drawn. */
  const [broken, setBroken] = useState<string | null>(null);
  if (content !== null && content === broken) return <FileChip itemId={itemId} file={file} />;
  return (
    <button
      type="button"
      className="pic"
      style={boxOf(image ?? PLACE)}
      disabled={image === null}
      aria-label={image ? `Open ${name}` : `${name}, loading`}
      onClick={(e) => show(file, e.currentTarget)}
    >
      {content !== null && (
        <img src={content} alt={name} draggable={false} onError={() => setBroken(content)} />
      )}
    </button>
  );
}

/** A picture that is not here: one of the web that he has not asked for, or one that failed. */
function Unloaded({ itemId, part }: { itemId: string; part: Extract<Part, { type: 'unloaded' }> }) {
  const store = useCoreStore();
  const conversationId = useCore((s) => s.conversation!.id);
  const { id, label, reason, loads } = part;
  const show = () =>
    void store.send({ method: 'showPicture', params: { conversationId, itemId, fileId: id } });
  return (
    <div className="bf">
      <button type="button" className="bf-m" disabled={loads} aria-busy={loads} onClick={show}>
        {loads ? <Ring /> : <ImageIcon size={16} aria-hidden="true" />}
        <span className="cut">{label}</span>
        {!loads && <small className="cut">{reason ?? 'Show'}</small>}
      </button>
    </div>
  );
}

/** Words of a reply as far as its reveal has come. `from`: where they begin in all its words. */
function Words({ body, reveal, from = 0 }: { body: Text; reveal: Reveal | null; from?: number }) {
  const text = 'markdown' in body ? body.markdown : body.text;
  const reached = reveal ? Math.max(0, Math.min(text.length, reveal.shown - from)) : text.length;
  const shown = shownEnd(text, reached);
  const slice = text.slice(0, shown);
  // One object for one cut, so that it is parsed once.
  const cut = useMemo(() => ({ text: slice }), [slice]);
  return (
    <Reply
      body={shown < text.length ? cut : body}
      edge={reveal ? reveal.shown - reveal.solid : 0}
      past={reveal ? Math.max(0, reveal.shown - from - shown) : 0}
    />
  );
}

/** Where each part stands in all the words: where its own begin, and where those up to it end.
 *  The words of two parts are a paragraph apart. */
function placesOf(parts: readonly Part[]) {
  let next = 0;
  let end = 0;
  return parts.map((part) => {
    const from = next;
    if (part.type === 'markdown') {
      end = from + part.text.length;
      next = end + 2;
    }
    return { from, end };
  });
}

interface PartsProps {
  itemId: string;
  parts: readonly Part[];
  reveal: Reveal | null;
}

function Parts({ itemId, parts, reveal }: PartsProps) {
  const pictures = parts.flatMap((part) => (part.type === 'pictures' ? part.pictures : []));
  const show = useViewer(itemId, seen(pictures));
  const places = placesOf(parts);
  return (
    <div className="parts">
      {parts.map((part, i) => {
        const { from, end } = places[i]!;
        if (part.type === 'markdown') {
          if (reveal && from > 0 && reveal.shown <= from) return null;
          return <Words key={i} body={part} reveal={reveal} from={from} />;
        }
        // A picture or a file shows when the reveal reaches it.
        if (reveal && reveal.shown < end) return null;
        switch (part.type) {
          case 'pictures':
            return (
              <div key={i} className={part.pictures.length > 1 ? 'pics many' : 'pics'}>
                {part.pictures.map((file, at) => (
                  <Picture key={at} itemId={itemId} file={file} show={show} />
                ))}
              </div>
            );
          case 'file': {
            const plays = playsAs(part.file);
            if (plays === 'video') return <Video key={i} itemId={itemId} file={part.file} />;
            if (plays === 'sound') return <Sound key={i} itemId={itemId} file={part.file} />;
            return <FileChip key={i} itemId={itemId} file={part.file} />;
          }
          case 'unloaded':
            return <Unloaded key={i} itemId={itemId} part={part} />;
          case 'widget':
            return <Widget key={i} itemId={itemId} file={part.file} reads={part.reads} />;
        }
      })}
    </div>
  );
}

interface Props {
  itemId: string;
  /** Without parts it is all `markdown`. */
  body: { markdown: string; parts: readonly Part[] };
  /** How far it shows, while it comes in. */
  reveal?: Reveal | null;
}

export const Said = ({ itemId, body, reveal = null }: Props) =>
  body.parts.length ? (
    <Parts itemId={itemId} parts={body.parts} reveal={reveal} />
  ) : (
    <Words body={body} reveal={reveal} />
  );

/** The list measures its rows again. A reply that comes in grows without the list drawing, and the
 *  rows below would stand over it until the browser reported its new height. */
export const Grown = createContext(() => {});

/** A reply, at its pace if it came faster than that. */
export function PacedSaid({ item, body }: { item: Item; body: Props['body'] }) {
  const { reveals } = useCoreStore();
  const reveal = reveals.at(item, useReducedMotion());
  const [, draw] = useReducer((frames: number) => frames + 1, 0);
  // Each frame of a reveal asks for the next one.
  useEffect(() => {
    if (!reveal) return;
    const frame = requestAnimationFrame(() => draw());
    return () => cancelAnimationFrame(frame);
  });
  const grown = useContext(Grown);
  /** The characters that show. None when no reveal goes on. */
  const step = reveal?.shown;
  const last = useRef(step);
  // Before this frame is painted: after each step of the reveal, and after its last one.
  useLayoutEffect(() => {
    if (step !== undefined || last.current !== undefined) grown();
    last.current = step;
  }, [grown, step]);
  return <Said itemId={item.id} body={body} reveal={reveal} />;
}
