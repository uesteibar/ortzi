// A file of a message of his, and of one that he has not sent. docs/design.md, "Attached files".
import { File as FileIcon } from 'lucide-react';
import { useState } from 'react';
import type { FileRef } from '../../core/types';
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

/** How a file that he sends shows before the core has it. */
export const sentFile = (file: Picked): FileRef => ({
  name: file.name,
  mimeType: file.mimeType,
  kind: pictureOf(file) ? 'image' : 'file',
  sizeBytes: file.sizeBytes,
  image: pictureOf(file),
});

export function Named({ name, sizeBytes }: { name: string; sizeBytes: number | null }) {
  return (
    <>
      <FileIcon size={16} aria-hidden="true" />
      <span className="cut">{name}</span>
      {sizeBytes !== null && <span className="fsize">{sizeText(sizeBytes)}</span>}
    </>
  );
}

function MessageFile({ file }: { file: FileRef }) {
  const [broken, setBroken] = useState(false);
  if (file.image && !broken)
    return (
      <img
        className="fpic"
        src={file.image}
        alt={file.name}
        draggable={false}
        onError={() => setBroken(true)}
      />
    );
  return (
    <div className="fchip">
      <Named name={file.name} sizeBytes={file.sizeBytes} />
    </div>
  );
}

export function MessageFiles({ files }: { files: readonly FileRef[] }) {
  return files.map((file, i) => <MessageFile key={i} file={file} />);
}
