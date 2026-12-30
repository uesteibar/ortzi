import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CoreStore } from '../../core/store';
import type { Conversation, Item } from '../../core/types';
import { heldBy, landed, shownNotes } from './sentNotes';
import type { SentNote } from './voice';

const user = (id: string, text: string, voiceSeconds: number | null, files: string[] = []) =>
  ({
    id,
    timeMs: 0,
    body: { type: 'user', text, steer: false, voiceSeconds, files: files.map((name) => ({ name })) },
  }) as unknown as Item;

const said = (id: string, voiceSeconds: number | null) => user(id, 'x', voiceSeconds);

const note = (id: number, seen: string[] = [], reason: string | null = null) =>
  ({ id, seconds: 7, seen: new Set(seen), reason }) as unknown as SentNote;

/** A message with files that he sent. */
const filed = (id: number, text: string, files = 1) =>
  ({ id, text, files: Array(files).fill({}), seen: new Set(), reason: null }) as unknown as SentNote;

const conversation = (items: Item[], queued: string[] = []) =>
  ({
    id: 'c',
    items,
    queue: { held: false, messages: queued.map((id) => ({ id, text: 'x' })) },
  }) as unknown as Conversation;

describe('the row of a sent note', () => {
  it.each([
    ['its message arrived', [said('old', 7), said('new', 7)], []],
    ['only an older note is there', [said('old', 7)], [1]],
    ['only typed text is new', [said('old', 7), said('new', null)], [1]],
  ])('is gone when %s', (_, items, shown) => {
    expect(shownNotes([note(1, ['old'])], items).map((n) => n.id)).toEqual(shown);
  });

  it('gives each message to one note, the first sent first, and none to a refused one', () => {
    const notes = [note(1, [], 'No words'), note(2), note(3)];
    expect(shownNotes(notes, [said('new', 7)]).map((n) => n.id)).toEqual([1, 3]);
  });

  it.each([
    ['its message arrived', [user('new', 'Look', null, ['a.png'])], []],
    ['only the same text without files is new', [user('new', 'Look', null)], [1]],
    ['only a message with other files is new', [user('new', 'Look', null, ['a', 'b'])], [1]],
  ])('with files is gone when %s', (_, items, shown) => {
    expect(shownNotes([filed(1, 'Look')], items).map((n) => n.id)).toEqual(shown);
  });
});

/** A store that holds one conversation, which the test changes. */
function store(first: Conversation) {
  let state = { conversation: first };
  const listeners = new Set<() => void>();
  return {
    core: {
      getState: () => state,
      subscribe(listener: () => void) {
        listeners.add(listener);
        return () => void listeners.delete(listener);
      },
    } as unknown as CoreStore,
    push(next: Conversation) {
      state = { conversation: next };
      listeners.forEach((listener) => listener());
    },
  };
}

describe('a note that the core took', () => {
  afterEach(() => void vi.useRealTimers());

  // The app's IPC does not keep the order of a push and an answer.
  it('keeps its row until its message is there', async () => {
    const before = conversation([]);
    const { core, push } = store(before);
    const done = vi.fn();
    void landed(core, 'c', note(1), heldBy(before)).then(done);
    await Promise.resolve();
    expect(done).not.toHaveBeenCalled();
    push(conversation([said('new', 7)]));
    await vi.waitFor(() => expect(done).toHaveBeenCalledWith('new'));
  });

  it('lets its row go when it waits in the queue', async () => {
    const before = conversation([]);
    const { core } = store(conversation([], ['q1']));
    expect(await landed(core, 'c', note(1), heldBy(before))).toBeNull();
  });

  it('does not keep its row for ever', async () => {
    vi.useFakeTimers();
    const before = conversation([]);
    const done = vi.fn();
    void landed(store(before).core, 'c', note(1), heldBy(before)).then(done);
    await vi.advanceTimersByTimeAsync(2000);
    expect(done).toHaveBeenCalledWith(null);
  });
});
