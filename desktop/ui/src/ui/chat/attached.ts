// The files that he added and has not sent, per composer, kept as typed text is (`drafts.ts`).
import { useSyncExternalStore } from 'react';
import type { FileSize, Fitting } from '../../core/types';

export const LIMIT_BYTES = 64 * 1024 * 1024;
const LIMIT_TEXT = '64 MB';
/** What a browser calls a picture that comes from the clipboard and not from a file. */
const CLIPBOARD_NAME = /^(image\.\w+)?$/;

export interface Picked {
  id: number;
  name: string;
  mimeType: string;
  sizeBytes: number;
  /** Its content, once it is read. */
  base64: string | null;
}

export type Read = (file: File) => Promise<string>;

/** A file that is read already. */
export type Held = Omit<Picked, 'id'>;

/** What a composer takes of the files that he adds to those it holds: the core says it. */
export type Fit = (held: FileSize[], added: FileSize[]) => Promise<Fitting>;

export const sizeOf = ({ name, mimeType, sizeBytes }: Omit<Held, 'base64'>): FileSize => ({
  name,
  mimeType,
  sizeBytes,
});

const readInWorker: Read = (file) =>
  new Promise((resolve, reject) => {
    // Written in one expression, so that the build makes a script of the worker.
    const worker = new Worker(new URL('./readFile.worker.ts', import.meta.url), { type: 'module' });
    const done = (content: string | null) => {
      worker.terminate();
      if (content === null) reject(new Error('unreadable'));
      else resolve(content);
    };
    worker.onmessage = ({ data }: MessageEvent<string | null>) => done(data);
    worker.onerror = () => done(null);
    worker.postMessage(file);
  });

const NONE: readonly Picked[] = [];

const isPicture = (file: File) => file.type.startsWith('image/');

/**
 * The files that a paste adds. Text stays text: a copy of text may bring a picture of itself along,
 * and that one is left.
 */
export function pasted(files: readonly File[], text: string, now: Date): File[] {
  const drawn = (file: File) => isPicture(file) && CLIPBOARD_NAME.test(file.name);
  if (text && files.every(drawn)) return [];
  const two = (n: number) => String(n).padStart(2, '0');
  const time = [now.getHours(), now.getMinutes(), now.getSeconds()].map(two).join('.');
  return files.map((file) => {
    if (!drawn(file)) return file;
    const kind = file.type.slice('image/'.length).split('+')[0];
    return new File([file], `Pasted image ${time}.${kind}`, { type: file.type });
  });
}

export function createAttached(read: Read) {
  /** A list is replaced, never changed: the screen compares it by identity. */
  const lists = new Map<string, readonly Picked[]>();
  /** Why the last files were not all taken. */
  const notes = new Map<string, string>();
  const listeners = new Set<() => void>();
  let lastId = 0;
  /** One choice of files is judged after the other, each against what the one before left. */
  let judged = Promise.resolve();

  const tell = () => {
    for (const listener of listeners) listener();
  };
  const list = (key: string) => lists.get(key) ?? NONE;

  function keep(key: string, files: readonly Picked[]) {
    if (files.length) lists.set(key, files);
    else lists.delete(key);
    tell();
  }

  /** The composer that holds the file now: it may have moved since it was added. */
  const holder = (id: number) => [...lists.keys()].find((key) => list(key).some((f) => f.id === id));

  async function fill(id: number, file: File) {
    let base64: string | null = null;
    try {
      base64 = await read(file);
    } catch {
      // Said below, to whoever holds it.
    }
    const key = holder(id);
    if (key === undefined) return;
    if (base64 === null) {
      notes.set(key, `${file.name} could not be read`);
      return keep(
        key,
        list(key).filter((f) => f.id !== id),
      );
    }
    keep(
      key,
      list(key).map((f) => (f.id === id ? { ...f, base64 } : f)),
    );
  }

  /** Lets go of the files over the limits of a message, says why, and reads the others. */
  async function judge(added: { id: number; file: File }[], fit: Fit, said: boolean) {
    const ids = new Set(added.map((a) => a.id));
    const holds = () => added.map((a) => holder(a.id)).find((key) => key !== undefined);
    const key = holds();
    if (key === undefined) return;
    const theirs = list(key).filter((f) => ids.has(f.id));
    const before = list(key).filter((f) => f.id < added[0]!.id);
    const left = new Set<number>();
    try {
      const { taken, refusal } = await fit(before.map(sizeOf), theirs.map(sizeOf));
      theirs.forEach((f, i) => void (taken[i] || left.add(f.id)));
      const now = holds();
      if (now === undefined) return;
      if (refusal && !said) notes.set(now, refusal);
      keep(
        now,
        list(now).filter((f) => !left.has(f.id)),
      );
    } catch {
      // The core checks again when the message goes.
    }
    for (const { id, file } of added) if (!left.has(id)) void fill(id, file);
  }

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    list,
    note: (key: string) => notes.get(key),
    /** Does any composer hold a file? */
    any: () => lists.size > 0,

    add(key: string, files: readonly File[], fit: Fit) {
      const large = files.filter((f) => f.size > LIMIT_BYTES).map((f) => f.name);
      if (large.length) {
        const are = large.length > 1 ? 'are' : 'is';
        notes.set(key, `${large.join(', ')} ${are} larger than ${LIMIT_TEXT}`);
      } else notes.delete(key);
      const added = files
        .filter((f) => f.size <= LIMIT_BYTES)
        .map((file) => {
          const picked: Picked = {
            id: ++lastId,
            name: file.name,
            mimeType: file.type || 'application/octet-stream',
            sizeBytes: file.size,
            base64: null,
          };
          return { picked, file };
        });
      keep(key, [...list(key), ...added.map((a) => a.picked)]);
      if (!added.length) return;
      const theirs = added.map((a) => ({ id: a.picked.id, file: a.file }));
      judged = judged.then(() => judge(theirs, fit, large.length > 0));
    },

    /** Files that come back from a message that did not go. */
    put(key: string, files: readonly Held[]) {
      if (!files.length) return;
      keep(key, [...list(key), ...files.map((f) => ({ ...f, id: ++lastId }))]);
    },

    remove(key: string, id: number) {
      notes.delete(key);
      keep(
        key,
        list(key).filter((f) => f.id !== id),
      );
    },

    /** Gives the files to a message: the composer is empty from now on. */
    take(key: string): readonly Picked[] {
      const files = list(key);
      notes.delete(key);
      keep(key, NONE);
      return files;
    },

    /** A draft changed its place, or became a session. */
    move(from: string, to: string) {
      const files = list(from);
      if (from === to || !files.length) return;
      lists.set(to, [...list(to), ...files]);
      notes.delete(from);
      keep(from, NONE);
    },
  };
}

export const attached = createAttached(readInWorker);

export const useAttached = (key: string) =>
  useSyncExternalStore(attached.subscribe, () => attached.list(key));

export const useAttachNote = (key: string) =>
  useSyncExternalStore(attached.subscribe, () => attached.note(key));
