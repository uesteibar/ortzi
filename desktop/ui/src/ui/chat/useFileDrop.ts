// Files dragged over the chat pane. The window also keeps a drop beside the pane from opening the
// file in its place.
import { useEffect, useRef, useState, type RefObject } from 'react';

const carriesFiles = (e: DragEvent) => !!e.dataTransfer?.types.includes('Files');

const refuse = (e: DragEvent) => {
  if (e.defaultPrevented || !carriesFiles(e)) return;
  e.preventDefault();
  e.dataTransfer!.dropEffect = 'none';
};

export function useNoStrayDrops() {
  useEffect(() => {
    window.addEventListener('dragover', refuse);
    window.addEventListener('drop', refuse);
    return () => {
      window.removeEventListener('dragover', refuse);
      window.removeEventListener('drop', refuse);
    };
  }, []);
}

/**
 * Takes the files that are dropped on the pane around `inside`, while `on`. Gives that pane while
 * files are over it.
 */
export function useFileDrop(
  inside: RefObject<HTMLElement | null>,
  on: boolean,
  drop: (files: File[]) => void,
): HTMLElement | null {
  const [over, setOver] = useState<HTMLElement | null>(null);
  const latest = useRef(drop);
  useEffect(() => {
    latest.current = drop;
  });
  useEffect(() => {
    const pane = inside.current?.closest('main');
    if (!on || !pane) return;
    const enter = (e: DragEvent) => {
      if (!carriesFiles(e)) return;
      e.preventDefault();
      setOver(pane);
    };
    const leave = (e: DragEvent) => {
      if (!pane.contains(e.relatedTarget as Node | null)) setOver(null);
    };
    const taken = (e: DragEvent) => {
      if (!carriesFiles(e)) return;
      e.preventDefault();
      setOver(null);
      latest.current([...e.dataTransfer!.files]);
    };
    pane.addEventListener('dragenter', enter);
    pane.addEventListener('dragover', enter);
    pane.addEventListener('dragleave', leave);
    pane.addEventListener('drop', taken);
    return () => {
      setOver(null);
      pane.removeEventListener('dragenter', enter);
      pane.removeEventListener('dragover', enter);
      pane.removeEventListener('dragleave', leave);
      pane.removeEventListener('drop', taken);
    };
  }, [inside, on]);
  return over;
}
