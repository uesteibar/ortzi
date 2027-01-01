// A picture of a message over the whole window, and its neighbours in that message.
import { ArrowDownToLine, Check, ChevronLeft, ChevronRight, X } from 'lucide-react';
import { Swap } from './Swap';
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react';
import type { FileRef } from '../core/types';
import { Ring, Told, told } from './chat/FileChip';
import { useFileWork } from './chat/fileWork';
import { boxOf } from './chat/Parts';
import { sizeText } from './chat/size';
import { useContent } from './content';
import { dragStrip } from './frame';
import { type Viewed, viewer } from './screen';
import { useEscape } from './useEscape';

const close = () => viewer.set(null);

/** The picture, whole in the window. A press makes it large, about the point that was pressed. */
function Stage({ file }: { file: FileRef }) {
  const content = useContent(file.image!.id, file);
  const stage = useRef<HTMLDivElement>(null);
  const picture = useRef<HTMLButtonElement>(null);
  /** Where he pressed, as a part of the picture. `null`: all of it is in sight. */
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  useLayoutEffect(() => {
    if (!at) return;
    const view = stage.current!;
    const large = picture.current!;
    view.scrollLeft = large.offsetLeft + at.x * large.offsetWidth - view.clientWidth / 2;
    view.scrollTop = large.offsetTop + at.y * large.offsetHeight - view.clientHeight / 2;
  }, [at]);
  const press = (event: MouseEvent) => {
    if (at) return setAt(null);
    const box = picture.current!.getBoundingClientRect();
    const byKey = event.detail === 0;
    setAt({
      x: byKey ? 0.5 : (event.clientX - box.left) / box.width,
      y: byKey ? 0 : (event.clientY - box.top) / box.height,
    });
  };
  return (
    <div
      className={at ? 'vw-s big' : 'vw-s'}
      ref={stage}
      onClick={(event) => event.target === event.currentTarget && close()}
    >
      <button
        type="button"
        className="vw-p"
        ref={picture}
        style={boxOf(file.image!)}
        aria-pressed={at !== null}
        onClick={press}
      >
        <img src={content ?? undefined} alt={file.name} draggable={false} />
      </button>
    </div>
  );
}

function Save({ seen, file }: { seen: Viewed; file: FileRef }) {
  const { conversationId, itemId } = seen;
  const { work, get, stop } = useFileWork({ conversationId, itemId, fileId: file.id });
  const busy = work?.is === 'getting';
  return (
    <>
      <button
        type="button"
        className="vw-b"
        aria-label={busy ? 'Stop' : undefined}
        onClick={() => (busy ? stop() : void get('save'))}
      >
        <Swap name={busy ? 'busy' : (work?.is ?? 'save')}>
          {busy ? <Ring /> : work?.is === 'saved' ? <Check size={16} /> : <ArrowDownToLine size={16} />}
        </Swap>
        <span>{told(work) ?? 'Save'}</span>
      </button>
      <Told work={work} />
    </>
  );
}

function Window({ seen }: { seen: Viewed }) {
  const { pictures, from } = seen;
  const dialog = useRef<HTMLDialogElement>(null);
  const [at, setAt] = useState(seen.at);
  const file = pictures[at]!;
  const many = pictures.length > 1;
  useEscape(true, close, true);
  useEffect(() => {
    const node = dialog.current!;
    node.showModal();
    node.focus();
    return () => {
      node.close();
      // Not what had the focus: a press with the mouse gives it to no button in WebKit.
      from.focus({ preventScroll: true });
    };
  }, [from]);

  // The arrow that he pressed goes at the last picture, and its focus with it.
  useLayoutEffect(() => {
    if (dialog.current!.open && !dialog.current!.contains(document.activeElement)) {
      dialog.current!.focus();
    }
  }, [at]);

  const go = (by: number) => setAt(Math.min(pictures.length - 1, Math.max(0, at + by)));
  const onKeyDown = (event: KeyboardEvent) => {
    if (many && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
      event.preventDefault();
      go(event.key === 'ArrowLeft' ? -1 : 1);
    }
    if (event.key !== 'Tab') return;
    // The system lets the focus out of a dialog at its ends.
    event.preventDefault();
    const stops = [...dialog.current!.querySelectorAll('button')];
    const now = stops.indexOf(document.activeElement as HTMLButtonElement);
    const next = event.shiftKey ? Math.max(now, 0) - 1 : now + 1;
    stops.at(next % stops.length)!.focus();
  };

  return (
    <dialog
      className="vw"
      ref={dialog}
      tabIndex={-1}
      aria-label={file.name}
      onKeyDown={onKeyDown}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <header {...dragStrip}>
        <span className="vw-n" aria-live="polite">
          <b className="cut">{file.name}</b>
          <small>
            {file.sizeBytes !== null && sizeText(file.sizeBytes)}
            {file.sizeBytes !== null && many && ' · '}
            {many && `${at + 1} of ${pictures.length}`}
          </small>
        </span>
        <Save key={file.id} seen={seen} file={file} />
        <button type="button" className="vw-b" aria-label="Close" onClick={close}>
          <X size={17} aria-hidden="true" />
        </button>
      </header>
      <Stage key={at} file={file} />
      {at > 0 && (
        <button type="button" className="vw-a l" aria-label="Previous picture" onClick={() => go(-1)}>
          <ChevronLeft size={20} aria-hidden="true" />
        </button>
      )}
      {at < pictures.length - 1 && (
        <button type="button" className="vw-a r" aria-label="Next picture" onClick={() => go(1)}>
          <ChevronRight size={20} aria-hidden="true" />
        </button>
      )}
    </dialog>
  );
}

export function Viewer() {
  const seen = viewer.use();
  return seen && <Window seen={seen} />;
}
