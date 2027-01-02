import { describe, expect, it, vi } from 'vitest';
import { createCoreStore, type ModelStore } from './store';
import type { CoreHandlers, CoreTransport } from './transport';
import type {
  BotRow,
  Call,
  Change,
  Conversation,
  Draft,
  Item,
  ModelPrefs,
  Part,
  Push,
  Roster,
} from './types';

function fakeCore(pins?: () => readonly string[], models?: ModelStore) {
  const calls: Call[] = [];
  const answers: Partial<Record<Call['method'], unknown>> = {};
  let handlers!: CoreHandlers;
  const refused = new Set<string>();
  const transport: CoreTransport = {
    start: (h) => {
      handlers = h;
    },
    call: (call) => {
      calls.push(call);
      const id = 'params' in call && (call.params as { conversationId?: string }).conversationId;
      if (refused.has(`${call.method} ${id}`)) return Promise.reject(new Error('Not found'));
      return Promise.resolve(answers[call.method] ?? null);
    },
    file: () => Promise.resolve(),
    media: () => Promise.resolve(''),
    widget: () => Promise.resolve({ url: '', digest: '' }),
  };
  const store = createCoreStore(transport, pins, models);
  return {
    store,
    calls,
    answers,
    refuse: (method: Call['method'], conversationId: string) =>
      void refused.add(`${method} ${conversationId}`),
    push: (push: Push) => handlers.push(push),
    connect: () => handlers.connected(),
    disconnect: () => handlers.disconnected(),
    methods: () => calls.map((c) => c.method),
  };
}

const reply = (id: string, markdown: string): Item => ({
  id,
  timeMs: 1,
  body: { type: 'reply', markdown, streaming: true, to: null, parts: [] },
});

function conversation(id: string, items: Item[], revision = 1): Conversation {
  return {
    id,
    revision,
    kind: 'botChat',
    botId: 'orbit',
    botName: 'Orbit',
    face: { shape: 'circle', color: '#7a5af5', paths: [], image: null },
    projectId: null,
    projectName: null,
    title: 'Bot chat',
    path: '',
    items,
    hasOlder: false,
    firstNewItemId: null,
    status: null,
    queue: { held: false, messages: [] },
    request: null,
    requestFolded: false,
    composer: {
      modelId: 'm',
      modelName: 'Model',
      effort: 'high',
      turnRunning: false,
      waits: false,
      approvals: null,
      refused: null,
      confirm: null,
      fallback: null,
      provider: null,
    },
    archive: { archived: false, allowed: false, reason: null },
    pin: { pinned: false, allowed: false },
    tasks: [],
    came: [],
  };
}

const bot = (id: string, preview: string): BotRow => ({
  id,
  name: id,
  face: { shape: 'circle', color: '#000000', paths: [], image: null },
  chat: { conversationId: `c_${id}`, preview, timeMs: 1, mark: 'none', unread: false },
  sessions: { needsYou: 0, working: 0, unread: 0, total: 0 },
  projects: [],
  shortList: [],
  pinned: false,
});

const roster = (revision: number, bots: BotRow[]): Roster => ({ revision, needsYou: [], pinned: [], bots });

const patch = (revision: number, change: Change, conversationId = 'a'): Push => ({
  event: 'patch',
  payload: { conversationId, revision, change },
});

/** Lets the store hear the answers of its calls. */
const answered = () => new Promise((done) => setTimeout(done));

function opened(items: Item[]) {
  const core = fakeCore();
  core.connect();
  core.store.open('a');
  core.push({ event: 'conversation', payload: conversation('a', items) });
  return core;
}

const markdownOf = (item: Item | undefined) =>
  item?.body.type === 'reply' ? item.body.markdown : undefined;

describe('replies that come in', () => {
  const words = 'reply '.repeat(500);
  const done = (id: string): Item => {
    const held = reply(id, words);
    return { ...held, body: { ...held.body, streaming: false } as Item['body'] };
  };
  /** How many characters of an item of the open conversation show, or `null` for all. */
  const shown = (core: ReturnType<typeof fakeCore>, at = 0) =>
    core.store.reveals.at(core.store.getState().conversation!.items[at]!, false)?.shown ?? null;

  it('reveals one that came whole and ended before a frame was drawn', () => {
    const core = opened([]);

    core.push(patch(2, { type: 'itemAdded', item: reply('i1', 'reply ') }));
    core.push(patch(3, { type: 'textAppended', itemId: 'i1', text: words }));
    core.push(patch(4, { type: 'itemReplaced', item: done('i1') }));

    expect(shown(core)).toBeLessThan(100);
  });

  it('reveals from the start one that streams when its chat opens, and no history', () => {
    const core = opened([done('i1'), reply('i2', words)]);

    expect(shown(core, 0)).toBeNull();
    expect(shown(core, 1)).toBeLessThan(100);
  });

  it('shows whole what ended in a chat that he left', () => {
    const core = opened([reply('i1', words)]);

    core.store.open('b');
    core.push({ event: 'conversation', payload: conversation('b', []) });
    core.store.open('a');
    core.push({ event: 'conversation', payload: conversation('a', [done('i1')], 2) });

    expect(shown(core)).toBeNull();
  });
});

describe('patches', () => {
  it('tells the screen once, with the next frame, of patches that come in a row', () => {
    const frames: (() => void)[] = [];
    vi.stubGlobal('requestAnimationFrame', (frame: () => void) => frames.push(frame));
    const core = opened([reply('i1', 'He')]);
    let told = 0;
    core.store.subscribe(() => told++);

    for (let revision = 2; revision < 12; revision++)
      core.push(patch(revision, { type: 'textAppended', itemId: 'i1', text: '.' }));

    expect(core.store.getState().conversation?.revision).toBe(11);
    expect(told).toBe(0);
    for (const frame of frames) frame();
    expect(told).toBe(1);
    vi.unstubAllGlobals();
  });

  it('appends streamed text to one item and leaves the others as they were', () => {
    const core = opened([reply('i1', 'old'), reply('i2', 'He')]);
    const before = core.store.getState().conversation!;

    core.push(patch(2, { type: 'textAppended', itemId: 'i2', text: 'llo' }));

    const after = core.store.getState().conversation!;
    expect(markdownOf(after.items[1])).toBe('Hello');
    expect(after.items[0]).toBe(before.items[0]);
    expect(after.queue).toBe(before.queue);
  });

  it('appends streamed text to the last words of a reply with a picture in it', () => {
    const parts: Part[] = [
      { type: 'markdown', text: 'Before' },
      { type: 'pictures', pictures: [] },
      { type: 'markdown', text: 'Af' },
    ];
    const held = reply('i1', 'Before\n\nAf');
    const core = opened([{ ...held, body: { ...held.body, parts } as Item['body'] }]);

    core.push(patch(2, { type: 'textAppended', itemId: 'i1', text: 'ter' }));

    const { body } = core.store.getState().conversation!.items[0]!;
    const grown = body.type === 'reply' ? body.parts : [];
    expect(grown).toEqual([...parts.slice(0, 2), { type: 'markdown', text: 'After' }]);
    // What stands before it is not drawn again.
    expect(grown[0]).toBe(parts[0]);
    expect(grown[1]).toBe(parts[1]);
  });

  it('changes the words of the status line and single steps, and keeps the others', () => {
    const step = (id: string, line: string, endedMs: number | null) => ({
      id,
      command: true,
      line,
      text: null,
      textCut: false,
      startedMs: 1,
      endedMs,
      failed: false,
    });
    const core = opened([]);
    const steps = [step('1', 'ls', 2), step('2', 'make', null)];
    const status = { text: 'make', command: true, openText: 'Running a command', startedAtMs: 1, steps };
    core.push(patch(2, { type: 'statusChanged', status }));

    core.push(patch(3, { type: 'stepsChanged', steps: [step('2', 'make', 9), step('3', 'pwd', null)] }));
    const said = { text: 'pwd', command: true, openText: 'Running a command' };
    core.push(patch(4, { type: 'statusSaid', ...said }));

    const after = core.store.getState().conversation!.status!;
    expect(after).toEqual({
      ...said,
      startedAtMs: 1,
      steps: [step('1', 'ls', 2), step('2', 'make', 9), step('3', 'pwd', null)],
    });
    expect(after.steps[0]).toBe(steps[0]);
  });

  it('ignores a patch that it already holds or that is for another conversation', () => {
    const core = opened([reply('i1', 'a')]);
    const before = core.store.getState().conversation;

    core.push(patch(1, { type: 'textAppended', itemId: 'i1', text: 'x' }));
    core.push(patch(2, { type: 'textAppended', itemId: 'i1', text: 'x' }, 'other'));

    expect(core.store.getState().conversation).toBe(before);
  });

  it('asks for a new snapshot when a revision is missing', () => {
    const core = opened([reply('i1', 'a')]);
    core.calls.length = 0;

    core.push(patch(3, { type: 'textAppended', itemId: 'i1', text: 'x' }));

    expect(core.calls).toEqual([{ method: 'openConversation', params: { conversationId: 'a' } }]);
    expect(markdownOf(core.store.getState().conversation!.items[0])).toBe('a');
  });
});

describe('the roster', () => {
  it('keeps the highest revision, and accepts a lower one after a reconnect', () => {
    const core = fakeCore();
    core.connect();
    core.push({ event: 'roster', payload: roster(5, [bot('orbit', 'five')]) });
    core.push({ event: 'roster', payload: roster(4, [bot('orbit', 'four')]) });
    expect(core.store.getState().roster!.revision).toBe(5);

    core.disconnect();
    core.connect();
    core.push({ event: 'roster', payload: roster(0, [bot('orbit', 'zero')]) });

    expect(core.store.getState().roster!.bots[0]!.chat.preview).toBe('zero');
  });

  it('keeps the rows that did not change, so their components do not draw again', () => {
    const core = fakeCore();
    core.connect();
    core.push({ event: 'roster', payload: roster(1, [bot('juno', 'm'), bot('orbit', 't')]) });
    const [juno, orbit] = core.store.getState().roster!.bots;

    core.push({ event: 'roster', payload: roster(2, [bot('orbit', 'new'), bot('juno', 'm')]) });

    const after = core.store.getState().roster!.bots;
    expect(after[1]).toBe(juno);
    expect(after[0]).not.toBe(orbit);
    expect(after[0]!.face).toBe(orbit!.face);
  });
});

describe('a chat that left the lists before it came', () => {
  /** He is on a session of Orbit that is listed and has not come, as at a start. */
  function waiting() {
    const core = fakeCore();
    core.connect();
    const orbit = bot('orbit', 'hello');
    const session = { conversationId: 's', title: 'S' };
    orbit.projects = [
      {
        id: 'p',
        name: 'Meridian',
        count: 1,
        mark: 'none',
        sessions: [session as BotRow['projects'][number]['sessions'][number]],
      },
    ];
    core.push({ event: 'roster', payload: roster(1, [bot('juno', 'hi'), orbit]) });
    core.store.open('s');
    core.calls.length = 0;
    const gone = () =>
      core.push({
        event: 'roster',
        payload: roster(2, [bot('juno', 'hi'), bot('orbit', 'hello')]),
      });
    return { ...core, gone };
  }

  it('gives way to the chat of its bot when the core no longer has it', async () => {
    const core = waiting();
    core.refuse('openConversation', 's');

    core.gone();
    await answered();

    expect(core.store.getState().openId).toBe('c_orbit');
    expect(core.methods()).toEqual(['openConversation', 'openConversation']);
  });

  it('stays when the core still has it, as an archived one', async () => {
    const core = waiting();

    core.gone();
    await answered();

    expect(core.store.getState().openId).toBe('s');
  });
});

describe('the open conversation', () => {
  it('closes the one that leaves the screen and ignores its late snapshot', () => {
    const core = opened([reply('i1', 'a')]);
    core.calls.length = 0;

    core.store.open('b');
    core.push({ event: 'conversation', payload: conversation('a', [], 9) });

    expect(core.calls).toEqual([
      { method: 'closeConversation', params: { conversationId: 'a' } },
      { method: 'openConversation', params: { conversationId: 'b' } },
    ]);
    expect(core.store.getState().conversation!.revision).toBe(1);
  });

  it('is opened again after a reconnect', () => {
    const core = opened([]);
    core.disconnect();
    core.calls.length = 0;

    core.connect();

    expect(core.methods()).toEqual(['openConversation']);
  });
});

describe('the pinned bots', () => {
  it('are told to the core after each connect and on each change, never while it is away', () => {
    let pins = ['orbit'];
    const core = fakeCore(() => pins);
    const told = () =>
      core.calls.flatMap((c) => (c.method === 'setPinnedBots' ? [c.params.botIds] : []));

    core.store.tellPins();
    expect(told()).toEqual([]);

    core.connect();
    pins = ['orbit', 'juno'];
    core.store.tellPins();
    core.disconnect();
    pins = [];
    core.store.tellPins();
    core.connect();

    expect(told()).toEqual([['orbit'], ['orbit', 'juno'], []]);
  });
});

describe('the prefs of his models', () => {
  const kept: ModelPrefs = { kept: ['opus'], efforts: { opus: 'max' } };

  function withStorage(first?: ModelPrefs) {
    let stored = first;
    const core = fakeCore(undefined, {
      stored: () => stored,
      store: (prefs) => void (stored = prefs),
    });
    const told = () =>
      core.calls.flatMap((c) => (c.method === 'setModelPrefs' ? [c.params.prefs] : []));
    return { ...core, told, stored: () => stored };
  }

  it('are told to the core after each connect, once there are any', () => {
    const core = withStorage();

    core.connect();
    expect(core.told()).toEqual([]);

    core.push({ event: 'modelPrefsChanged', payload: kept });
    core.disconnect();
    core.connect();

    expect(core.told()).toEqual([kept]);
  });

  it('are stored whole as the core says them, and shown to the screen', () => {
    const core = withStorage({ kept: null, efforts: {} });
    core.connect();

    core.push({ event: 'modelPrefsChanged', payload: kept });

    expect(core.stored()).toEqual(kept);
    expect(core.store.getState().modelPrefs).toEqual(kept);
  });
});

describe('a new session', () => {
  const meridian = { botId: 'orbit', projectId: 'p_meridian' };
  const draft: Draft = {
    place: {
      ...meridian,
      botName: 'Orbit',
      projectName: 'Meridian',
      face: { shape: 'circle', color: '#7a5af5', paths: [], image: null },
      label: 'Orbit › Meridian',
    },
    composer: {
      modelId: 'm',
      modelName: 'Model',
      effort: 'high',
      turnRunning: false,
      waits: false,
      approvals: null,
      refused: null,
      confirm: null,
      fallback: null,
      provider: null,
    },
  };

  async function drafting() {
    const core = opened([]);
    core.answers.draft = draft;
    core.calls.length = 0;
    await core.store.startDraft(meridian);
    return core;
  }

  it('takes the place of the open conversation, and leaving it brings that one back', async () => {
    const core = await drafting();

    expect(core.methods()).toEqual(['draft', 'closeConversation']);
    expect(core.store.getState()).toMatchObject({ openId: null, conversation: null, draft });

    core.store.leaveDraft();

    expect(core.store.getState()).toMatchObject({ openId: 'a', draft: null });
  });

  it('keeps a late pick for the draft that it was made in, not for the one on screen', async () => {
    const core = await drafting();
    const { place } = core.store.getState().draft!;
    const other = { botId: 'orbit', projectId: null };
    core.answers.draft = { ...draft, place: { ...draft.place, ...other } };
    await core.store.startDraft(other);

    core.store.pickForDraft({ effort: 'low' }, place);

    expect(core.store.getState().draft!.composer.effort).toBe('high');
    core.answers.draft = draft;
    await core.store.startDraft(meridian);
    expect(core.store.getState().draft!.composer.effort).toBe('low');
  });

  it('starts the session with what he picked for its place, and opens it', async () => {
    const core = await drafting();
    core.store.pickForDraft({ effort: 'low' });
    core.store.leaveDraft();
    await core.store.startDraft(meridian);
    core.answers.createSession = 's_new';
    core.calls.length = 0;

    await core.store.startSession('Hello');

    expect(core.calls[0]).toEqual({
      method: 'createSession',
      params: { place: meridian, text: 'Hello', modelId: 'm', effort: 'low' },
    });
    expect(core.store.getState()).toMatchObject({ openId: 's_new', draft: null });
  });

  it('makes the session with a voice note, the transcript being the message', async () => {
    const core = opened([]);
    core.answers.draft = draft;
    await core.store.startDraft(meridian);
    core.answers.createSession = 's_new';
    core.calls.length = 0;
    const voice = { audioBase64: 'c291bmQ=', mimeType: 'audio/mp4', seconds: 7 };

    await core.store.startSession('', { voice });

    expect(core.calls[0]).toMatchObject({ method: 'createSession', params: { text: '', voice } });
  });

  it('does not take him out of another draft when the session is made', async () => {
    const core = opened([]);
    core.answers.draft = draft;
    await core.store.startDraft(meridian);
    let made!: (id: string) => void;
    core.answers.createSession = new Promise<string>((resolve) => (made = resolve));
    const started = core.store.startSession('Hello');
    const elsewhere = { ...draft, place: { ...draft.place, botId: 'other' } };
    core.answers.draft = elsewhere;
    await core.store.startDraft(elsewhere.place);
    made('s_new');
    await started;

    expect(core.store.getState()).toMatchObject({ openId: null, draft: { place: elsewhere.place } });
  });

  it('names no model when the draft knows none, so that the bot takes its own', async () => {
    const core = opened([]);
    const composer = { ...draft.composer, modelId: '', modelName: '' };
    core.answers.draft = { ...draft, composer };
    await core.store.startDraft(meridian);
    core.answers.createSession = 's_new';
    core.calls.length = 0;

    await core.store.startSession('Hello');

    expect(core.calls[0]!.params).not.toHaveProperty('modelId', '');
  });

  // A gateway lists its models after the draft may have opened, and then pushes a roster.
  const unlisted: Draft = { ...draft, composer: { ...draft.composer, modelId: '', modelName: '' } };
  const listed: Push = { event: 'roster', payload: roster(1, [bot('orbit', 'hi')]) };

  async function draftingUnlisted() {
    const core = opened([]);
    core.answers.draft = unlisted;
    await core.store.startDraft(meridian);
    core.answers.draft = draft;
    return core;
  }

  it('learns the models with the next roster, and keeps what he picked', async () => {
    const core = await draftingUnlisted();
    core.store.pickForDraft({ effort: 'low' });
    const { place } = core.store.getState().draft!;

    core.push(listed);
    await answered();

    const now = core.store.getState().draft!;
    expect(now.composer).toEqual({ ...draft.composer, effort: 'low' });
    expect(now.place).toBe(place);
  });

  it('keeps the model that he picked over the one that the core offers', async () => {
    const core = await draftingUnlisted();
    core.store.pickForDraft({ modelId: 'his', modelName: 'His model' });

    core.push(listed);
    await answered();

    expect(core.store.getState().draft!.composer).toMatchObject({
      modelId: 'his',
      modelName: 'His model',
    });
  });

  it('does not come back when its answer arrives after he left it', async () => {
    const core = await draftingUnlisted();

    core.push(listed);
    core.store.leaveDraft();
    await answered();

    expect(core.store.getState()).toMatchObject({ openId: 'a', draft: null });
  });

  it('is asked again when a roster came while it was on its way', async () => {
    const core = opened([]);
    core.answers.draft = unlisted;
    const started = core.store.startDraft(meridian);
    core.answers.draft = draft;
    core.push(listed);
    await started;
    await answered();

    expect(core.store.getState().draft!.composer.modelName).toBe('Model');
  });

  it('delivers desktop notification pushes to onNotice subscribers', () => {
    const { store, push } = fakeCore();
    const received: unknown[] = [];
    const off = store.onNotice((notice) => received.push(notice));
    const show = {
      type: 'show' as const,
      conversationId: 's_1',
      botId: 'alpha',
      kind: 'approval' as const,
      title: 'Alpha wants approval',
      subtitle: 'Atlas',
      text: 'rm -rf ./x',
      count: 1,
      alert: true,
      replace: false,
      atMs: 1,
    };
    push({ event: 'notice', payload: show });
    push({ event: 'notice', payload: { type: 'remove', conversationId: 's_1' } });
    off();
    push({ event: 'notice', payload: { type: 'remove', conversationId: 's_2' } });
    expect(received).toEqual([show, { type: 'remove', conversationId: 's_1' }]);
  });
});
