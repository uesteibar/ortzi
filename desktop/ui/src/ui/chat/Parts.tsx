// What a bot says: its words, with its pictures and files where it put them. The core cuts a text
// into these parts. docs/design.md, "Files and pictures in a message".
import { Image as ImageIcon } from 'lucide-react';
import { useState, type CSSProperties } from 'react';
import type { FileRef, Part } from '../../core/types';
import { useContent } from '../content';
import { useCore, useCoreStore } from '../core';
import { viewer } from '../screen';
import { FileChip, Ring } from './FileChip';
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

function Parts({ itemId, parts }: { itemId: string; parts: readonly Part[] }) {
  const pictures = parts.flatMap((part) => (part.type === 'pictures' ? part.pictures : []));
  const show = useViewer(itemId, seen(pictures));
  return (
    <div className="parts">
      {parts.map((part, i) => {
        switch (part.type) {
          case 'markdown':
            return <Reply key={i} body={part} />;
          case 'pictures':
            return (
              <div key={i} className={part.pictures.length > 1 ? 'pics many' : 'pics'}>
                {part.pictures.map((file, at) => (
                  <Picture key={at} itemId={itemId} file={file} show={show} />
                ))}
              </div>
            );
          case 'file':
            return <FileChip key={i} itemId={itemId} file={part.file} />;
          case 'unloaded':
            return <Unloaded key={i} itemId={itemId} part={part} />;
        }
      })}
    </div>
  );
}

interface Props {
  itemId: string;
  /** Without parts it is all `markdown`. */
  body: { markdown: string; parts: readonly Part[] };
}

export const Said = ({ itemId, body }: Props) =>
  body.parts.length ? <Parts itemId={itemId} parts={body.parts} /> : <Reply body={body} />;
