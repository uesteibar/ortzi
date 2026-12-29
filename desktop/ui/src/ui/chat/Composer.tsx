// Enter sends. While a turn runs, Enter steers and Queue is the second choice, and with
// nothing typed the send button is Stop. Under a card that waits for him, Enter only sends: the
// core then queues the text, or takes it as the answer to a question.
import { ArrowUp, ChevronDown, ListPlus, Mic, Paperclip, Square } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react';
import { draftKey } from '../../core/store';
import type { Effort, QueuedMessage } from '../../core/types';
import { showToast } from '../archive';
import { useCore, useCoreStore } from '../core';
import { chord } from '../keys';
import { useEscape } from '../useEscape';
import { drafts } from './drafts';
import { EFFORT_LABEL } from './effort';
import { ModelPicker } from './ModelPicker';
import { Recording } from './Recording';
import { startSession, voiceRoute } from './sentNotes';
import { useSent, useTake, voiceNotes } from './voice';

const MAX_PX = 180;

interface Props {
  /** `null` in the draft of a new session: the first message creates it. */
  conversationId: string | null;
  /** The queued message whose text is in the field, if he edits one. */
  editing: QueuedMessage | null;
  onEdited(): void;
}

export function Composer({ conversationId, editing, onEdited }: Props) {
  const store = useCoreStore();
  // The draft of a new session, else the open conversation.
  const botName = useCore((s) => (s.draft ? s.draft.place.botName : s.conversation?.botName));
  // A turn that he can steer or stop. While a card waits for him it runs too, but the card is the
  // only thing that asks, and the composer stays calm under it.
  const turn = useCore(
    (s) => !s.conversation?.request && !!(s.draft ?? s.conversation)?.composer.turnRunning,
  );
  const model = useCore((s) => (s.draft ?? s.conversation)?.composer.modelName);
  const effort = useCore((s) => (s.draft ?? s.conversation)?.composer.effort ?? 'high');
  const modelId = useCore((s) => (s.draft ?? s.conversation)?.composer.modelId ?? '');
  const question = useCore((s) => s.conversation?.request?.type === 'question');
  const place = useCore((s) => s.draft?.place);
  const textKey = conversationId ?? (place ? draftKey(place) : '');
  const sent = useSent(textKey);
  const making = useCore((s) => !conversationId && s.making.has(textKey));
  // A draft makes one session: while its first message or note is on its way, what comes after it
  // waits.
  const held = making || (!conversationId && sent.some((note) => note.reason === null));
  /** The model chip, while its popover is open. */
  const [picker, setPicker] = useState<HTMLElement | null>(null);

  /** A draft keeps the choice for its first message. A session takes it at once. */
  const choose = (choice: { modelId?: string; modelName?: string; effort?: Effort }) => {
    if (!conversationId) return store.pickForDraft(choice);
    const { modelId, effort } = choice;
    if (modelId) void store.send({ method: 'setModel', params: { conversationId, modelId } });
    if (effort) void store.send({ method: 'setEffort', params: { conversationId, effort } });
  };

  const draft = useSyncExternalStore(drafts.subscribe, () => drafts.get(textKey) ?? '');
  const [edit, setEdit] = useState({ id: editing?.id, text: editing?.text ?? '' });
  // Editing takes the field over. The draft waits underneath.
  if (edit.id !== editing?.id) setEdit({ id: editing?.id, text: editing?.text ?? '' });
  const text = editing ? edit.text : draft;
  const has = text.trim().length > 0;
  const field = useRef<HTMLTextAreaElement>(null);
  const take = useTake(textKey);
  /** The voice note has the composer. While he edits a queued message it waits underneath. */
  const voicing = !!take && !editing;

  // Nothing records unseen: not behind another conversation, nor behind an edit.
  useEffect(() => () => voiceNotes.leave(textKey), [textKey]);
  useEffect(() => {
    if (editing) voiceNotes.leave(textKey);
  }, [editing, textKey]);

  const write = (value: string) => {
    if (editing) return setEdit({ id: editing.id, text: value });
    drafts.set(textKey, value);
  };

  useEscape(editing !== null, onEdited);

  // The field is measured at the height of one line. Its box keeps its own height meanwhile, or the
  // conversation above would grow for that instant and the browser would scroll it back.
  useLayoutEffect(() => {
    const node = field.current;
    if (!node) return;
    const box = node.parentElement!;
    box.style.height = `${box.getBoundingClientRect().height}px`;
    node.style.height = 'auto';
    node.style.height = `${Math.min(node.scrollHeight, MAX_PX)}px`;
    box.style.height = '';
  }, [text, voicing]);

  // The field takes a free focus, also when it comes back after a voice note.
  useLayoutEffect(() => {
    const free = !document.activeElement || document.activeElement === document.body;
    if (editing || free) field.current?.focus();
  }, [editing, voicing]);

  // A cursor in the field of each draft that he opens.
  useLayoutEffect(() => {
    if (place) field.current?.focus();
  }, [place]);

  const record = async () => {
    const failure = await voiceNotes.start(textKey);
    if (!failure) return;
    showToast({ label: failure });
    field.current?.focus();
  };

  const sendVoice = () => {
    const { seen, give } = voiceRoute(store, conversationId);
    return voiceNotes.send(textKey, seen, give);
  };

  /** The field empties at once. What the core refuses comes back, before what he typed since. */
  const give = async (method: 'send' | 'queue') => {
    const value = text.trim();
    write('');
    const taken = conversationId
      ? await store.send({ method, params: { conversationId, text: value } })
      : 'result' in (await startSession(store, value));
    if (taken) return;
    const since = drafts.get(textKey);
    write(since ? `${value}\n${since}` : value);
  };

  const submit = async () => {
    if (editing && conversationId) {
      if (!has) return;
      const params = { conversationId, messageId: editing.id, text: text.trim() };
      if (await store.send({ method: 'editQueued', params })) onEdited();
    } else if (has) {
      if (!held) await give('send');
    }
    else if (turn && conversationId) await store.send({ method: 'stop', params: { conversationId } });
  };

  const stops = turn && !has && !editing;
  let label = 'Send';
  if (stops) label = 'Stop';
  else if (editing) label = 'Save to the queue';
  else if (question) label = 'Answer';
  else if (turn) label = 'Steer';

  let hint = '';
  if (editing) hint = 'Editing the queued message · ↵ saves it';
  else if (turn && has) hint = `↵ steer · ${chord('↵')} queue`;

  let placeholder = `Message ${botName}`;
  if (question) placeholder = 'Another answer';
  else if (turn) placeholder = `Steer ${botName} while it works`;

  if (voicing)
    return (
      <Recording
        take={take}
        held={held}
        onDiscard={() => voiceNotes.discard(textKey)}
        onSend={() => void sendVoice()}
      />
    );

  return (
    <div className="composer">
      <textarea
        ref={field}
        rows={1}
        aria-label="Message"
        data-composer=""
        placeholder={placeholder}
        value={text}
        onChange={(e) => write(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return;
          e.preventDefault();
          if (!(e.metaKey || e.ctrlKey)) void submit();
          else if (turn && has && !editing) void give('queue');
        }}
      />
      <div className="crow">
        {/* Files come in a later task. Their place is drawn. */}
        <button type="button" className="ib" aria-label="Attach a file" disabled>
          <Paperclip size={17} />
        </button>
        <button
          type="button"
          className="ib"
          aria-label="Record a voice note"
          title="Record a voice note"
          disabled={!!editing}
          onClick={() => void record()}
        >
          <Mic size={17} />
        </button>
        <button
          type="button"
          className="chip"
          title="Model and effort"
          aria-haspopup="dialog"
          aria-expanded={picker !== null}
          onClick={(e) => setPicker(e.currentTarget)}
        >
          <span className="cut">
            {[model, EFFORT_LABEL[effort]].filter(Boolean).join(' · ')}
          </span>
          <ChevronDown size={13} />
        </button>
        {picker && (
          <ModelPicker
            anchor={picker}
            modelId={modelId}
            effort={effort}
            onModel={({ id, name }) => choose({ modelId: id, modelName: name })}
            onEffort={(level) => choose({ effort: level })}
            onClose={() => {
              setPicker(null);
              field.current!.focus();
            }}
          />
        )}
        <span className="grow" />
        <span className="khint">{hint}</span>
        {turn && !editing && (
          <button
            type="button"
            className="qbtn"
            title="Send after this turn"
            disabled={!has}
            onClick={() => {
              void give('queue');
              field.current!.focus();
            }}
          >
            <ListPlus size={15} />
            <span>Queue</span>
          </button>
        )}
        <button
          type="button"
          className={`send${stops ? ' stop' : ''}`}
          aria-label={label}
          title={stops ? label : `${label} (↵)`}
          aria-busy={making || undefined}
          disabled={!stops && (!has || held)}
          onClick={() => {
            void submit();
            field.current!.focus();
          }}
        >
          <span className="send-c">
            {making ? (
              <span className="mk mk-work" aria-hidden="true" />
            ) : stops ? (
              <Square size={12} strokeWidth={2} />
            ) : (
              <ArrowUp size={17} strokeWidth={2} />
            )}
          </span>
        </button>
      </div>
    </div>
  );
}
