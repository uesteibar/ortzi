import { describe, expect, it } from 'vitest';
import { createCoreStore, draftKey } from './store';
import type { CoreHandlers, CoreTransport } from './transport';
import type { BotRow, Call, Draft, PlaceRef, Roster } from './types';

const place = (botId: string, projectId: string | null = null): PlaceRef => ({ botId, projectId });

const bot = (id: string, sessions: string[] = []): BotRow => ({
  id,
  name: id,
  face: { shape: 'circle', color: '#000000', paths: [], image: null },
  chat: { conversationId: `c_${id}`, preview: '', timeMs: 1, mark: 'none', unread: false },
  sessions: { needsYou: 0, working: 0, unread: 0, total: sessions.length },
  projects: sessions.length
    ? [
        {
          id: null,
          name: 'No project',
          count: sessions.length,
          mark: 'none',
          sessions: sessions.map((conversationId) => ({
            conversationId,
            title: conversationId,
            timeMs: 1,
            mark: 'none',
            unread: false,
            archive: { archived: false, allowed: true, reason: null },
            pin: { pinned: false, allowed: true },
          })),
        },
      ]
    : [],
  shortList: [],
  pinned: false,
});

/** A core with the bots `a`, `b` and `c`, and the drafts that hold something in `written`. */
function app() {
  let handlers!: CoreHandlers;
  let revision = 0;
  const written = new Set<string>();
  const transport: CoreTransport = {
    start: (h) => void (handlers = h),
    call: (call: Call) => {
      if (call.method === 'createSession') return Promise.resolve('s_new');
      if (call.method !== 'draft') return Promise.resolve(null);
      const { botId, projectId } = call.params.place;
      return Promise.resolve({
        place: { botId, projectId, label: botId, face: bot(botId).face },
        composer: { modelId: 'm', modelName: 'Model', effort: 'high' },
      } as unknown as Draft);
    },
    file: () => Promise.resolve(),
    media: () => Promise.resolve(''),
    widget: () => Promise.resolve({ url: '', digest: '' }),
  };
  const store = createCoreStore(transport, undefined, undefined, (key) => written.has(key));
  const tell = (bots: BotRow[]) =>
    handlers.push({
      event: 'roster',
      payload: { revision: ++revision, needsYou: [], pinned: [], bots } as Roster,
    });
  handlers.connected();
  tell([bot('a'), bot('b', ['s_1']), bot('c')]);
  /** What is on screen. */
  const on = () => {
    const { openId, draft } = store.getState();
    return draft ? `draft ${draft.place.botId}` : openId;
  };
  return {
    store,
    on,
    tell,
    written,
    back: () => store.go(-1),
    forward: () => store.go(1),
  };
}

describe('back and forward', () => {
  it('walk the places he was in, and do nothing at either end', async () => {
    const { store, on, back, forward } = app();
    for (const id of ['c_a', 'c_b', 'c_c']) store.open(id);

    await back();
    await back();
    await back();
    expect(on()).toBe('c_a');
    expect(store.canGo(-1)).toBe(false);
    await forward();
    await forward();
    await forward();
    expect(on()).toBe('c_c');
    expect(store.canGo(1)).toBe(false);
  });

  it('lose the forward places with a new move', async () => {
    const { store, on, back } = app();
    for (const id of ['c_a', 'c_b']) store.open(id);
    await back();
    store.open('c_c');

    expect(store.canGo(1)).toBe(false);
    await back();
    expect(on()).toBe('c_a');
  });

  it('skip a session that was archived and a bot that was removed', async () => {
    const { store, on, back, forward, tell } = app();
    for (const id of ['c_a', 's_1', 'c_a', 'c_c', 'c_b']) store.open(id);
    tell([bot('a'), bot('b')]);

    await back();
    expect(on()).toBe('c_a');
    expect(store.canGo(-1)).toBe(false);
    await forward();
    expect(on()).toBe('c_b');
  });

  it('keep a new session with something in it, and not an empty one', async () => {
    const { store, on, back, written } = app();
    store.open('c_a');
    await store.startDraft(place('b'));
    store.open('c_c');
    await back();
    expect(on()).toBe('c_a');

    written.add(draftKey(place('b')));
    await store.startDraft(place('b'));
    store.open('c_c');
    await back();
    expect(on()).toBe('draft b');
    await back();
    expect(on()).toBe('c_a');
  });

  it('forget a new session that was emptied after he left it', async () => {
    const { store, on, back, written } = app();
    store.open('c_a');
    written.add(draftKey(place('b')));
    await store.startDraft(place('b'));
    store.open('c_c');
    written.clear();

    await back();
    expect(on()).toBe('c_a');
  });

  it('take a new session that was sent for the session that it became', async () => {
    const { store, on, back, forward, tell, written } = app();
    store.open('c_a');
    written.add(draftKey(place('b')));
    await store.startDraft(place('b'));
    await store.startSession('hello');
    // The composer empties its field once the session is made.
    written.clear();
    tell([bot('a'), bot('b', ['s_1', 's_new']), bot('c')]);
    expect(on()).toBe('s_new');

    await back();
    expect(on()).toBe('c_a');
    await forward();
    expect(on()).toBe('s_new');
  });

  it('end where the last of two quick presses points', async () => {
    const { store, on, back, written } = app();
    store.open('c_a');
    written.add(draftKey(place('b')));
    await store.startDraft(place('b'));
    store.open('c_c');

    await Promise.all([back(), back()]);
    expect(on()).toBe('c_a');
  });
});
