// Below the transcript: the request card, the queue tray and the composer.
import { ListPlus, Pause, Pencil, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { useCore, useCoreStore } from '../core';
import { Fold, Folded, useNew } from '../Fold';
import { T2_MS } from '../motion';
import { Composer } from './Composer';
import { RequestCard } from './RequestCard';

function Tray({ conversationId, onEdit }: { conversationId: string; onEdit(id: string): void }) {
  const store = useCoreStore();
  const queue = useCore((s) => s.conversation!.queue);
  const isNew = useNew(queue.messages.map((message) => message.id));
  if (!queue.messages.length) return null;
  const Icon = queue.held ? Pause : ListPlus;
  return (
    <div
      className={`tray${queue.held ? ' held' : ''}`}
      role="group"
      aria-label={queue.held ? 'Queue held' : 'Queued messages'}
    >
      <span className="tray-l">
        <Icon size={15} />
        {queue.held ? 'Queue held' : 'Queued'}
      </span>
      <div className="tray-items">
        {queue.messages.map((message) => (
          <Folded className="qi" key={message.id} moves={isNew(message.id)} ms={T2_MS}>
            <span className="qt cut">{message.text}</span>
            <button
              type="button"
              className="ib"
              title="Edit"
              aria-label="Edit the queued message"
              data-act="edit-queued"
              onClick={() => onEdit(message.id)}
            >
              <Pencil size={15} />
            </button>
            <button
              type="button"
              className="ib"
              title="Remove"
              aria-label="Remove the queued message"
              onClick={() =>
                void store.send({
                  method: 'removeQueued',
                  params: { conversationId, messageId: message.id },
                })
              }
            >
              <Trash2 size={15} />
            </button>
          </Folded>
        ))}
      </div>
      {queue.held && (
        <button
          type="button"
          className="btn btn-s"
          onClick={() => void store.send({ method: 'resumeQueue', params: { conversationId } })}
        >
          Resume
        </button>
      )}
    </div>
  );
}

/** In place of the composer: an archived session takes no input until it is restored. */
function Archived({ conversationId }: { conversationId: string }) {
  const store = useCoreStore();
  return (
    <div className="shelved">
      <span>Archived</span>
      <button
        type="button"
        className="btn btn-s"
        onClick={() => void store.send({ method: 'restore', params: { conversationId } })}
      >
        Restore
      </button>
    </div>
  );
}

export function Foot({ conversationId }: { conversationId: string }) {
  const [editingId, setEditingId] = useState<string | null>(null);
  // A message that was sent or removed meanwhile is no longer being edited.
  const editing = useCore(
    (s) => s.conversation!.queue.messages.find((m) => m.id === editingId) ?? null,
  );
  const archived = useCore((s) => s.conversation!.archive.archived);
  const queued = useCore((s) => s.conversation!.queue.messages.length > 0);
  if (archived) {
    return (
      <div className="foot">
        <div className="foot-in">
          <Archived conversationId={conversationId} />
        </div>
      </div>
    );
  }
  return (
    <div className="foot">
      <div className="foot-in">
        <RequestCard conversationId={conversationId} />
        <Fold open={queued} ms={T2_MS}>
          <Tray conversationId={conversationId} onEdit={setEditingId} />
        </Fold>
        <Composer
          conversationId={conversationId}
          editing={editing}
          onEdited={() => setEditingId(null)}
        />
      </div>
    </div>
  );
}
