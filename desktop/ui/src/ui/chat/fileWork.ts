// What goes on with a file of a message: it is got to be opened or saved. Kept here and not in the
// chip, as rows out of sight are not drawn, and as the viewer saves the same files.
import type { FileAct, FileOf } from '../../core/transport';
import { useCoreStore } from '../core';
import { value } from '../screen';

/** How long it says that a file is saved. */
const SAVED_MS = 2500;

export type Work =
  | { is: 'getting'; act: FileAct }
  | { is: 'saved' }
  | { is: 'failed'; act: FileAct; reason: string };

const works = value<Readonly<Record<string, Work | undefined>>>({});
const keyOf = ({ conversationId, itemId, fileId }: FileOf) =>
  `${conversationId}|${itemId}|${fileId}`;

export function useFileWork(of: FileOf) {
  const store = useCoreStore();
  const key = keyOf(of);
  const work = works.use()[key];
  const put = (next: Work | undefined) => works.set({ ...works.get(), [key]: next });
  return {
    work,
    async get(act: FileAct) {
      const mine: Work = { is: 'getting', act };
      put(mine);
      const reason = await store.file(act, of);
      // He stopped it.
      if (works.get()[key] !== mine) return;
      if (reason !== null) return put({ is: 'failed', act, reason });
      if (act === 'open') return put(undefined);
      const saved: Work = { is: 'saved' };
      put(saved);
      setTimeout(() => works.get()[key] === saved && put(undefined), SAVED_MS);
    },
    stop() {
      put(undefined);
      void store.send({ method: 'stopFile', params: { fileId: of.fileId } });
    },
  };
}
