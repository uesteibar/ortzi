// The roster and what is on screen, as the core last described them: the open conversation,
// or the draft of a new session.
import { createHistory, draftKey } from './history';
import { applyPatch } from './patch';
import { createPictureCache } from './pictureCache';
import { changedBy, createReveals } from './reveals';
import { share } from './share';
import type { CoreTransport, FileAct, FileOf, Locked, WidgetTheme } from './transport';
import type {
  Approval,
  Call,
  Composer,
  Conversation,
  Draft,
  FoundMessages,
  ModelPrefs,
  Notice,
  PlaceRef,
  Push,
  Roster,
  VoiceNote,
  Attachment,
} from './types';

export interface CoreState {
  roster: Roster | null;
  /** The conversation on screen. It stays until the next one arrives. */
  conversation: Conversation | null;
  /** The conversation that he asked for. */
  openId: string | null;
  /** The empty new session on screen. Then no conversation is open. */
  draft: Draft | null;
  /** The drafts whose session is being made, by `draftKey`. */
  making: ReadonlySet<string>;
  /** What the core last said of his models: lists that hang on it are asked for again. */
  modelPrefs: ModelPrefs | null;
  /** The chats in which the words of the finder were said, for the query that it names. */
  said: FoundMessages | null;
}

/** What this device stores of his models, whole and as the core said it. It is never edited here. */
export interface ModelStore {
  stored(): ModelPrefs | undefined;
  store(prefs: ModelPrefs): void;
}

export type CoreStore = ReturnType<typeof createCoreStore>;

/** What he can choose for a session before it exists. */
type Choice = Partial<Pick<Composer, 'modelId' | 'modelName' | 'provider' | 'effort'>>;
/** A new session asks unless `approval` says otherwise. */
type Picks = Choice & { approval?: 'off' };

export { draftKey };

const inWords = (error: unknown) => (error instanceof Error ? error.message : String(error));

/**
 * `pinned`: the bots that this screen keeps pinned, in his order. The core is told them, and what
 * `models` stores. `holds`: whether this screen keeps something written or attached for the draft
 * of that key.
 */
export function createCoreStore(
  transport: CoreTransport,
  pinned?: () => readonly string[],
  models?: ModelStore,
  holds: (key: string) => boolean = () => false,
) {
  let state: CoreState = {
    roster: null,
    conversation: null,
    openId: null,
    draft: null,
    making: new Set(),
    modelPrefs: null,
    said: null,
  };
  let online = false;
  let rosterRevision = -1;
  /** How many rosters have come, so that an answer can tell whether one came after it was asked. */
  let rosters = 0;
  /** The conversation that the draft took the place of. */
  let from: string | null = null;
  /** What was picked in the drafts, by `draftKey`. It lasts as long as the visit. */
  const choices = new Map<string, Picks>();
  const listeners = new Set<() => void>();
  const refusals = new Set<(reason: string) => void>();
  const noticeListeners = new Set<(notice: Notice) => void>();
  /** Opened from outside the lists, as an archived session is from the finder: still places. */
  const unlisted = new Set<string>();
  /** The bot in whose lists a conversation is. */
  const listing = (conversationId: string) =>
    state.roster?.bots.find(
      (bot) =>
        bot.chat.conversationId === conversationId ||
        bot.projects.some((p) => p.sessions.some((s) => s.conversationId === conversationId)),
    );
  const listed = (conversationId: string) => !!listing(conversationId);
  const history = createHistory({
    exists: (visit) => {
      if ('draft' in visit) {
        const { botId, projectId } = visit.draft;
        const bot = state.roster?.bots.find((b) => b.id === botId);
        return !!bot && (projectId === null || bot.projects.some((p) => p.id === projectId));
      }
      return listed(visit.conversationId) || unlisted.has(visit.conversationId);
    },
    holds: (place) => state.making.has(draftKey(place)) || holds(draftKey(place)),
  });
  /** How many times he has moved, so that a late draft does not take him from where he went. */
  let moves = 0;
  /** A frame is asked for, to tell the screen of patches. */
  let waiting = false;

  function tell() {
    waiting = false;
    for (const listener of listeners) listener();
  }

  function set(next: Partial<CoreState>) {
    state = { ...state, ...next };
    tell();
  }

  /** For patches, which can come by the hundred: the screen hears of them with its next frame. */
  function setSoon(next: Partial<CoreState>) {
    state = { ...state, ...next };
    // Node, where the tests of the store run, has no frames.
    if (typeof requestAnimationFrame !== 'function') return tell();
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(tell);
  }

  /** The replies of the open conversation that show at a pace. */
  const reveals = createReveals();

  /** Read from the core as they are drawn. A read that fails is silent, and is asked again. */
  const pictures = createPictureCache(
    (id) => transport.call({ method: 'picture', params: { id } }) as Promise<string>,
  );

  /** One call and its answer, or why it failed, for a caller that says so itself. */
  async function attempt<T>(call: Call): Promise<{ result: T } | { reason: string }> {
    try {
      return { result: (await transport.call(call)) as T };
    } catch (error) {
      return { reason: inWords(error) };
    }
  }

  const announce = (reason: string) => {
    for (const listener of refusals) listener(reason);
  };

  /** One call and its answer. `null` when it failed: `onRefused` then hears why. */
  async function ask<T>(call: Call): Promise<{ result: T } | null> {
    const answer = await attempt<T>(call);
    if ('result' in answer) return answer;
    announce(answer.reason);
    return null;
  }

  /** One intent. `false` when it failed. */
  const send = async (call: Call) => (await ask(call)) !== null;

  const openCall = (conversationId: string) =>
    void send({ method: 'openConversation', params: { conversationId } });

  const closeCall = (conversationId: string) =>
    void send({ method: 'closeConversation', params: { conversationId } });

  /** While the core is away this does nothing: it is told with the next connect. */
  function tellPins() {
    if (online && pinned) {
      void send({ method: 'setPinnedBots', params: { botIds: [...pinned()] } });
    }
  }

  /** Puts a conversation on screen. The one that leaves it is closed. */
  function open(conversationId: string) {
    moves += 1;
    if (state.roster && !listed(conversationId)) unlisted.add(conversationId);
    history.visit({ conversationId });
    show(conversationId);
  }

  function show(conversationId: string) {
    const previous = state.openId;
    if (previous === conversationId) return;
    set({ openId: conversationId, draft: null });
    if (!online) return;
    if (previous !== null) closeCall(previous);
    openCall(conversationId);
  }

  /** A draft's composer as the core offers it, with what he picked for that place. */
  const picked = ({ place, composer }: Draft): Composer => {
    const { approval, ...choice } = choices.get(draftKey(place)) ?? {};
    const { approvals } = composer;
    return {
      ...composer,
      ...choice,
      approvals: approvals && approval ? { ...approvals, current: approval } : approvals,
    };
  };

  /**
   * A `Draft` is not pushed, and the models may be listed after it was made. So the draft on screen
   * is asked for again. Only its composer is taken, and a failure leaves it as it is.
   */
  async function refreshDraft() {
    const place = state.draft?.place;
    if (!place) return;
    const { botId, projectId } = place;
    let fresh: Draft;
    try {
      fresh = (await transport.call({
        method: 'draft',
        params: { place: { botId, projectId } },
      })) as Draft;
    } catch {
      return;
    }
    // He may have left the draft or changed its place meanwhile.
    const { draft } = state;
    if (!draft || draftKey(draft.place) !== draftKey(place)) return;
    set({ draft: share(draft, { ...draft, composer: picked(fresh) }) });
  }

  /**
   * A conversation that he asked for can leave the lists before it comes. An archived one still
   * comes. A gateway can also be without it, when the list that showed it was the one kept from
   * the last run: then the chat of its bot takes its place.
   */
  async function leaveIfGone(conversationId: string, botId: string) {
    const answer = await attempt({ method: 'openConversation', params: { conversationId } });
    if ('result' in answer || !online || state.openId !== conversationId) return;
    const bot = state.roster?.bots.find((b) => b.id === botId) ?? state.roster?.bots[0];
    // There is nothing to close: the core no longer has it.
    set({ openId: null, conversation: null });
    if (bot) open(bot.chat.conversationId);
  }

  function receive(push: Push) {
    switch (push.event) {
      case 'roster': {
        if (push.payload.revision < rosterRevision) return;
        rosterRevision = push.payload.revision;
        rosters += 1;
        const { openId, conversation } = state;
        const waited = openId !== null && conversation?.id !== openId ? openId : null;
        const botId = waited === null ? undefined : listing(waited)?.id;
        set({ roster: share(state.roster, push.payload) });
        if (waited !== null && botId !== undefined && !listed(waited)) {
          void leaveIfGone(waited, botId);
        }
        pictures.again();
        void refreshDraft();
        return;
      }
      case 'conversation': {
        if (push.payload.id !== state.openId) return;
        const held = state.conversation;
        if (held?.id !== push.payload.id) reveals.clear();
        push.payload.items.forEach(reveals.heard);
        set({ conversation: share(held?.id === push.payload.id ? held : null, push.payload) });
        pictures.again();
        return;
      }
      case 'patch': {
        const next = applyPatch(state.conversation, push.payload);
        if (next === 'gap') openCall(push.payload.conversationId);
        else if (next !== 'ignore') {
          // Now: the screen hears of the patches of one frame as one.
          changedBy(push.payload.change, next.items).forEach(reveals.heard);
          setSoon({ conversation: next });
        }
        return;
      }
      case 'modelPrefsChanged':
        models?.store(push.payload);
        set({ modelPrefs: push.payload });
        return;
      case 'messagesFound':
        set({ said: push.payload });
        return;
      case 'notice':
        for (const listener of noticeListeners) listener(push.payload);
    }
  }

  /** Asks for the empty new session of a place and puts it on screen. `false` when refused. */
  async function showDraft(place: PlaceRef, record: boolean) {
    const seen = rosters;
    const move = ++moves;
    const answer = await ask<Draft>({ method: 'draft', params: { place } });
    if (!answer) return false;
    // He went elsewhere while the core answered.
    if (move !== moves) return true;
    const draft = answer.result;
    const previous = state.openId;
    from = previous ?? from;
    if (record) history.visit({ draft: { botId: place.botId, projectId: place.projectId } });
    set({
      draft: { ...draft, composer: picked(draft) },
      openId: null,
      conversation: null,
    });
    if (previous !== null && online) closeCall(previous);
    // The app's IPC does not keep the order of a push and an answer.
    if (rosters !== seen) void refreshDraft();
    return true;
  }

  transport.start({
    push: receive,
    connected: () => {
      online = true;
      tellPins();
      const prefs = models?.stored();
      if (prefs) void send({ method: 'setModelPrefs', params: { prefs } });
      if (state.openId !== null) openCall(state.openId);
    },
    disconnected: () => {
      online = false;
      rosterRevision = -1;
    },
  });

  return {
    getState: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** Hears why an intent failed, each time one does. */
    onRefused(listener: (reason: string) => void) {
      refusals.add(listener);
      return () => void refusals.delete(listener);
    },
    /** Hears desktop notification instructions from the core (show, replace, remove). */
    onNotice(listener: (notice: Notice) => void) {
      noticeListeners.add(listener);
      return () => void noticeListeners.delete(listener);
    },
    ask,
    attempt,
    send,
    pictures,
    reveals,

    /** Opens or saves a file of a message. `null` when it is done, else why not. */
    file: (act: FileAct, of: FileOf): Promise<string | null> =>
      transport.file(act, of).then(() => null, inWords),

    /** The address of a file that plays, or why there is none. */
    media: (of: FileOf): Promise<{ url: string } | { reason: string }> =>
      transport.media(of).then(
        (url) => ({ url }),
        (error) => ({ reason: inWords(error) }),
      ),

    /** Where a frame loads a bot's HTML, locked, or why it can not. */
    widget: (
      of: FileOf,
      theme: WidgetTheme,
      allowed: readonly string[],
    ): Promise<Locked | { reason: string }> =>
      transport.widget(of, theme, allowed).catch((error) => ({ reason: inWords(error) })),

    open,
    tellPins,

    /** Shows the empty new session of a place. */
    async startDraft(place: PlaceRef) {
      await showDraft(place, true);
    },

    /** Whether there is a place to go back (-1) or forward (1) to. */
    canGo: (direction: -1 | 1) => history.can(direction),

    async go(direction: -1 | 1) {
      const step = history.step(direction);
      if (!step) return;
      const { visit, undo } = step;
      if ('draft' in visit) {
        if (!(await showDraft(visit.draft, false))) undo();
      } else {
        moves += 1;
        show(visit.conversationId);
      }
    },

    /** Back to what the draft covered. */
    leaveDraft() {
      const { draft, roster } = state;
      if (!draft) return;
      const botChat = roster?.bots.find((b) => b.id === draft.place.botId)?.chat.conversationId;
      const back = from ?? botChat;
      if (back) open(back);
    },

    /** For the draft on screen, or for the one of `place`, which he may have left meanwhile. */
    pickForDraft(choice: Choice, place: PlaceRef | undefined = state.draft?.place) {
      if (!place) return;
      const key = draftKey(place);
      choices.set(key, { ...choices.get(key), ...choice });
      const { draft } = state;
      if (!draft || draftKey(draft.place) !== key) return;
      set({ draft: { ...draft, composer: { ...draft.composer, ...choice } } });
    },

    approveForDraft(choice: Approval) {
      const { draft } = state;
      const approvals = draft?.composer.approvals;
      if (!draft || !approvals) return;
      const key = draftKey(draft.place);
      choices.set(key, { ...choices.get(key), approval: choice === 'off' ? 'off' : undefined });
      const composer = { ...draft.composer, approvals: { ...approvals, current: choice } };
      set({ draft: { ...draft, composer } });
    },

    /**
     * The first message makes the draft a session. With a `voice` note the transcript is the
     * message and `text` is not read. A refused text is announced; why a note or files were refused
     * is for the caller to show. `made` hears of the session before the screen does.
     */
    async startSession(
      text: string,
      { voice, attachments }: { voice?: VoiceNote; attachments?: Attachment[] } = {},
      made?: (conversationId: string) => void,
    ): Promise<{ result: string } | { reason: string }> {
      const { draft } = state;
      if (!draft) return { reason: 'No new session is open' };
      const { botId, projectId } = draft.place;
      const { modelId, effort } = draft.composer;
      const key = draftKey(draft.place);
      set({ making: new Set(state.making).add(key) });
      const answer = await attempt<string>({
        method: 'createSession',
        // A gateway may not have said its models yet: then the bot takes its own.
        params: {
          place: { botId, projectId },
          text,
          modelId: modelId || undefined,
          effort,
          voice,
          attachments,
          approval: choices.get(key)?.approval,
        },
      });
      set({ making: new Set([...state.making].filter((other) => other !== key)) });
      if ('reason' in answer) {
        if (!voice && !attachments) announce(answer.reason);
        return answer;
      }
      choices.delete(draftKey(draft.place));
      history.became({ botId, projectId }, answer.result);
      made?.(answer.result);
      // He may have gone elsewhere while the core made it.
      if (state.draft && draftKey(state.draft.place) === draftKey(draft.place)) open(answer.result);
      return answer;
    },
  };
}
