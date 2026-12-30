// What a restart would lose: all of it lives in memory, the UI's or the core's.
import type { CoreStore } from '../core/store';
import type { Conversation } from '../core/types';
import { attached } from '../ui/chat/attached';
import { drafts } from '../ui/chat/drafts';
import { sentList } from '../ui/chat/sent';
import { voiceNotes } from '../ui/chat/voice';

/**
 * Gives the question "would a restart lose something?" for one core. The core keeps queued
 * messages itself, and says so only of a conversation that is asked for, so those seen with a
 * queue are remembered. A queue can only be made in a conversation that is on screen.
 */
export function watchUnsent(core: CoreStore): () => Promise<boolean> {
  const queued = new Set<string>();
  core.subscribe(() => {
    const { conversation } = core.getState();
    if (conversation?.queue.messages.length) queued.add(conversation.id);
  });

  const stillQueued = async (conversationId: string) => {
    const call = { method: 'conversation', params: { conversationId } } as const;
    const answer = await core.attempt<Conversation>(call);
    return 'result' in answer && answer.result.queue.messages.length > 0;
  };

  return async () => {
    if (drafts.any() || attached.any() || voiceNotes.any() || sentList.any()) return true;
    return (await Promise.all([...queued].map(stillQueued))).includes(true);
  };
}
