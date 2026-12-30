// The files of a message before he sends it, above the text field. docs/design.md, "Attached files".
import { X } from 'lucide-react';
import type { Picked } from './attached';
import { Named, pictureOf } from './FileViews';

interface Props {
  files: readonly Picked[];
  onRemove(id: number): void;
}

export function ComposerFiles({ files, onRemove }: Props) {
  return (
    <ul className="cfiles" aria-label="Attached files">
      {files.map((file) => {
        const picture = pictureOf(file);
        return (
          <li key={file.id} className={picture ? 'cpic' : 'cfile'}>
            {picture ? (
              <img src={picture} alt={file.name} title={file.name} draggable={false} />
            ) : (
              <Named name={file.name} sizeBytes={file.sizeBytes} />
            )}
            <button
              type="button"
              className="crm"
              aria-label={`Remove ${file.name}`}
              onClick={() => onRemove(file.id)}
            >
              <X size={12} />
            </button>
          </li>
        );
      })}
    </ul>
  );
}
