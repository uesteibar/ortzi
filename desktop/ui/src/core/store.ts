// The roster and the open conversation, as the core last described them.
import { applyPatch } from './patch';
import { share } from './share';
import type { CoreTransport } from './transport';
import type { Call, Conversation, Push, Roster } from './types';

export interface CoreState {
  roster: Roster | null;
  /** The conversation on screen. It stays until the next one arrives. */
  conversation: Conversation | null;
  /** The conversation that he asked for. */
  openId: string | null;
  /** Why the last intent failed. */
  error: string | null;
}

export type CoreStore = ReturnType<typeof createCoreStore>;

export function createCoreStore(transport: CoreTransport) {
  let state: CoreState = { roster: null, conversation: null, openId: null, error: null };
  let online = false;
  let rosterRevision = -1;
  const listeners = new Set<() => void>();

  function set(next: Partial<CoreState>) {
    state = { ...state, ...next };
    for (const listener of listeners) listener();
  }

  /** One intent. `false` when it failed: the reason is then in the state. */
  async function send(call: Call): Promise<boolean> {
    try {
      await transport.call(call);
      if (state.error !== null) set({ error: null });
      return true;
    } catch (error) {
      set({ error: error instanceof Error ? error.message : String(error) });
      return false;
    }
  }

  const openCall = (conversationId: string) =>
    void send({ method: 'openConversation', params: { conversationId } });

  function receive(push: Push) {
    switch (push.event) {
      case 'roster':
        if (push.payload.revision < rosterRevision) return;
        rosterRevision = push.payload.revision;
        set({ roster: share(state.roster, push.payload) });
        return;
      case 'conversation': {
        if (push.payload.id !== state.openId) return;
        const held = state.conversation;
        set({ conversation: share(held?.id === push.payload.id ? held : null, push.payload) });
        return;
      }
      case 'patch': {
        const next = applyPatch(state.conversation, push.payload);
        if (next === 'gap') openCall(push.payload.conversationId);
        else if (next !== 'ignore') set({ conversation: next });
      }
    }
  }

  transport.start({
    push: receive,
    connected: () => {
      online = true;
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
    send,
    /** Puts a conversation on screen. The one that leaves it is closed. */
    open(conversationId: string) {
      const previous = state.openId;
      if (previous === conversationId) return;
      set({ openId: conversationId, error: null });
      if (!online) return;
      if (previous !== null) {
        void send({ method: 'closeConversation', params: { conversationId: previous } });
      }
      openCall(conversationId);
    },
  };
}
