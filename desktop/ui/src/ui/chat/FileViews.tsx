// A file of a message of his, and of one that he has not sent. docs/design.md, "Attached files".
import { File as FileIcon } from 'lucide-react';
import { useState } from 'react';
import type { FileRef } from '../../core/types';
import { useContent } from '../content';
import { useCoreStore } from '../core';
import type { Picked } from './attached';

const UNITS = ['B', 'KB', 'MB'];

export function sizeText(bytes: number) {
  let size = bytes;
  let unit = 0;
  for (; size >= 1024 && unit < UNITS.length - 1; unit++) size /= 1024;
  return `${unit < 2 ? Math.round(size) : Number(size.toFixed(1))} ${UNITS[unit]}`;
}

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
  sizeBytes: number | null;
  /** The picture to draw. Without one, or when it can not be read, the file is its name. */
  src: string | null;
  width?: number;
  height?: number;
}

function Shown({ name, sizeBytes, src, width, height }: ShownProps) {
  const [broken, setBroken] = useState<string | null>(null);
  if (src !== null && src !== broken)
    return (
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
  return (
    <div className="fchip">
      <Named name={name} sizeBytes={sizeBytes} />
    </div>
  );
}

function MessageFile({ file }: { file: FileRef }) {
  const { image } = file;
  const content = useContent(image?.id ?? null, file);
  const { pictures } = useCoreStore();
  const src = image && (content ?? pictures.get(sentKey(file)) ?? blank(image.width, image.height));
  return (
    <Shown
      name={file.name}
      sizeBytes={file.sizeBytes}
      src={src}
      width={image?.width}
      height={image?.height}
    />
  );
}

export function MessageFiles({ files }: { files: readonly FileRef[] }) {
  return files.map((file, i) => <MessageFile key={i} file={file} />);
}

/** The files of what he sent and the core does not have yet. */
export function SentFiles({ files }: { files: readonly Picked[] }) {
  return files.map((file) => (
    <Shown key={file.id} name={file.name} sizeBytes={file.sizeBytes} src={pictureOf(file)} />
  ));
}
