// The files of a message before he sends it, above the text field. docs/design.md, "Attached files".
import { X } from 'lucide-react';
import type { Picked } from './attached';
import { type ReactNode, useLayoutEffect, useRef } from 'react';
import { useNew } from '../Fold';
import { play, T2_MS, useLeave } from '../motion';
import { Named, pictureOf } from './FileViews';

interface Props {
  files: readonly Picked[];
  onRemove(id: number): void;
}

/** A chip with no room beside it, as it comes and as it goes. */
const narrow = (node: HTMLElement): Keyframe[] => [
  { opacity: 1, width: `${node.getBoundingClientRect().width}px`, marginRight: '0px', overflow: 'hidden' },
  { opacity: 0, width: '0px', marginRight: '-6px', overflow: 'hidden' },
];

function Chip({ moves, className, children }: { moves: boolean; className: string; children: ReactNode }) {
  const own = useRef<HTMLLIElement>(null);
  const leaving = useLeave({ frames: narrow, ms: T2_MS }, () => true, own);
  useLayoutEffect(() => {
    if (moves) play(own.current!, narrow(own.current!).reverse(), T2_MS);
    // Only as it comes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return (
    <li className={className} ref={leaving}>
      {children}
    </li>
  );
}

export function ComposerFiles({ files, onRemove }: Props) {
  const isNew = useNew(files.map((file) => String(file.id)));
  return (
    <ul className="cfiles" aria-label="Attached files">
      {files.map((file) => {
        const picture = pictureOf(file);
        return (
          <Chip key={file.id} className={picture ? 'cpic' : 'cfile'} moves={isNew(String(file.id))}>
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
          </Chip>
        );
      })}
    </ul>
  );
}
