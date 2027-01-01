// A file of a message, his or a bot's: a press opens it in the system's app, or saves one that may
// not open. docs/design.md, "Files and pictures in a message".
import { ArrowDownToLine, Check, File as FileIcon, FileX } from 'lucide-react';
import { Swap } from '../Swap';
import type { FileRef } from '../../core/types';
import { useCore } from '../core';
import { useFileWork, type Work } from './fileWork';
import { sizeText } from './size';

export const SAVED = 'Saved to Downloads';

/** Something is on its way. How much of it is there is not known. */
export function Ring() {
  return (
    <svg className="ring" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <circle cx="8" cy="8" r="6.5" />
      <circle cx="8" cy="8" r="6.5" pathLength="1" />
    </svg>
  );
}

/** What came of it, in words. */
export const told = (work: Work | undefined) =>
  work?.is === 'saved' ? SAVED : work?.is === 'failed' ? work.reason : null;

/** The same for a screen reader: it does not hear of a button whose words change. */
export const Told = ({ work }: { work: Work | undefined }) => (
  <span className="unseen unsaid" aria-live="polite">
    {told(work)}
  </span>
);

interface Props {
  itemId: string;
  file: FileRef;
  /** It stands in his message: white on ink. */
  his?: boolean;
}

export function FileChip({ itemId, file, his }: Props) {
  const conversationId = useCore((s) => s.conversation!.id);
  const { work, get, stop } = useFileWork({ conversationId, itemId, fileId: file.id });
  const { name, sizeBytes, opens, gone } = file;
  if (gone !== null)
    return (
      <div className="bf gone">
        <span className="bf-m">
          <FileX size={16} aria-hidden="true" />
          <span className="bf-n cut">{name}</span>
          <small>{gone}</small>
        </span>
      </div>
    );
  const busy = work?.is === 'getting';
  const act = opens ? 'open' : 'save';
  const size = sizeBytes === null ? null : sizeText(sizeBytes);
  const small = told(work) ?? size;
  const press = () => {
    if (busy) stop();
    else void get(work?.is === 'failed' ? work.act : act);
  };
  const SaveIcon = work?.is === 'saved' ? Check : ArrowDownToLine;
  return (
    <div className={his ? 'bf his' : 'bf'}>
      <button
        type="button"
        className="bf-m"
        aria-label={`${busy ? 'Stop' : opens ? 'Open' : 'Save'} ${name}${size ? `, ${size}` : ''}`}
        onClick={press}
      >
        {busy ? <Ring /> : <FileIcon size={16} aria-hidden="true" />}
        <span className="bf-n cut">{name}</span>
        {small !== null && <small className="cut">{small}</small>}
      </button>
      {opens && (
        <button
          type="button"
          className="bf-s"
          aria-label={`Save ${name}`}
          disabled={busy}
          onClick={() => void get('save')}
        >
          <Swap name={work?.is === 'saved' ? 'saved' : 'save'}>
            <SaveIcon size={15} />
          </Swap>
        </button>
      )}
      <Told work={work} />
    </div>
  );
}
