// A file of a message of his, and of one that he has not sent. docs/design.md, "Attached files".
import { File as FileIcon } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { FileRef } from '../../core/types';
import { useContent } from '../content';
import { useCoreStore } from '../core';
import type { Picked } from './attached';
import { playsAs } from './playing';
import { Sound, Video } from './Players';
import { FileChip } from './FileChip';
import { seen, useViewer } from './Parts';
import { sizeText } from './size';

/** A picture of the file, when its content is one and is read. */
export const pictureOf = ({ mimeType, base64 }: Picked) =>
  base64 !== null && mimeType.startsWith('image/') ? `data:${mimeType};base64,${base64}` : null;

/** Under which the content of a file that he sends is held, until the core's is read. */
export const sentKey = ({ name, sizeBytes }: { name: string; sizeBytes: number | null }) =>
  `sent:${sizeBytes}:${name}`;

/** Holds the place of a picture that is not read yet: nothing to see, of its size. */
const blank = (width: number, height: number) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"/>`,
  )}`;

export function Named({ name, sizeBytes }: { name: string; sizeBytes: number | null }) {
  return (
    <>
      <FileIcon size={16} aria-hidden="true" />
      <span className="cut">{name}</span>
      {sizeBytes !== null && <span className="fsize">{sizeText(sizeBytes)}</span>}
    </>
  );
}

interface ShownProps {
  name: string;
  /** The picture to draw. Without one, or when it can not be read, the file is its `chip`. */
  src: string | null;
  width?: number;
  height?: number;
  chip: ReactNode;
  /** Shows it large. */
  onPress?(from: HTMLElement): void;
}

function Shown({ name, src, width, height, chip, onPress }: ShownProps) {
  const [broken, setBroken] = useState<string | null>(null);
  if (src === null || src === broken) return chip;
  const picture = (
    <img
      className="fpic"
      src={src}
      width={width}
      height={height}
      alt={name}
      draggable={false}
      onError={() => setBroken(src)}
    />
  );
  if (!onPress) return picture;
  return (
    <button
      type="button"
      className="fopen"
      aria-label={`Open ${name}`}
      onClick={(event) => onPress(event.currentTarget)}
    >
      {picture}
    </button>
  );
}

interface MessageFileProps {
  itemId: string;
  file: FileRef;
  show(file: FileRef, from: HTMLElement): void;
}

function MessageFile({ itemId, file, show }: MessageFileProps) {
  const plays = playsAs(file);
  if (plays === 'video') return <Video itemId={itemId} file={file} />;
  if (plays === 'sound') return <Sound itemId={itemId} file={file} />;
  return <ShownFile itemId={itemId} file={file} show={show} />;
}

function ShownFile({ itemId, file, show }: MessageFileProps) {
  const { image } = file;
  const content = useContent(image?.id ?? null, file);
  const { pictures } = useCoreStore();
  const src = image && (content ?? pictures.get(sentKey(file)) ?? blank(image.width, image.height));
  return (
    <Shown
      name={file.name}
      src={src}
      width={image?.width}
      height={image?.height}
      chip={<FileChip itemId={itemId} file={file} his />}
      onPress={(from) => show(file, from)}
    />
  );
}

export function MessageFiles({ itemId, files }: { itemId: string; files: readonly FileRef[] }) {
  const show = useViewer(itemId, seen(files));
  return files.map((file, i) => <MessageFile key={i} itemId={itemId} file={file} show={show} />);
}

/** The files of what he sent and the core does not have yet. */
export function SentFiles({ files }: { files: readonly Picked[] }) {
  return files.map((file) => (
    <Shown
      key={file.id}
      name={file.name}
      src={pictureOf(file)}
      chip={
        <div className="fchip">
          <Named name={file.name} sizeBytes={file.sizeBytes} />
        </div>
      }
    />
  ));
}
