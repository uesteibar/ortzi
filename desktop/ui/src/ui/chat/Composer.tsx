// Enter sends. While a turn runs, Enter steers and Queue is the second choice, and with
// nothing typed the send button is Stop. Under a card that waits for him, Enter only sends: the
// core then queues the text, or takes it as the answer to a question. Files are never a steer:
// during a turn the core queues them.
import {
  ArrowUp,
  ChevronDown,
  ListPlus,
  Mic,
  Paperclip,
  Shield,
  ShieldOff,
  Square,
} from 'lucide-react';
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';
import { createPortal } from 'react-dom';
import { draftKey } from '../../core/store';
import type {
  Approval,
  Call,
  Effort,
  ModelList,
  ModelOption,
  QueuedMessage,
} from '../../core/types';
import { showToast } from '../archive';
import { useCore, useCoreStore } from '../core';
import { press } from '../keymap';
import { chord } from '../keys';
import { usePrefs } from '../prefs';
import { textSize } from '../textSize';
import { useAnswer } from '../useAnswer';
import { useEscape } from '../useEscape';
import { ApprovalPicker } from './ApprovalPicker';
import { attached, pasted, useAttached, useAttachNote } from './attached';
import { ComposerFiles } from './ComposerFiles';
import { drafts } from './drafts';
import { EFFORT_LABEL } from './effort';
import { EffortPicker } from './EffortPicker';
import { ModelPicker } from './ModelPicker';
import { Recording } from './Recording';
import { sentList, useSent } from './sent';
import { filesRoute, startSession, voiceRoute } from './sentNotes';
import { useFileDrop } from './useFileDrop';
import { useValueFocus } from './useValueFocus';
import { useTake, voiceNotes } from './voice';

const MAX_PX = 180;

/** The choices under the field, each with a chip and a popover. */
type Chip = 'model' | 'effort' | 'approvals';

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
  // Until the core has read the settings there is nothing to show.
  const approvals = useCore((s) => (s.draft ?? s.conversation)?.composer.approvals);
  const approval = approvals?.rows.find((row) => row.choice === approvals.current);
  const modelId = useCore((s) => (s.draft ?? s.conversation)?.composer.modelId ?? '');
  const question = useCore((s) => s.conversation?.request?.type === 'question');
  /** The card that asks for a value. */
  const asks = useCore((s) => {
    const request = s.conversation?.request;
    return request?.type === 'secret' || request?.type === 'login' ? request.id : undefined;
  });
  const place = useCore((s) => s.draft?.place);
  const textKey = conversationId ?? (place ? draftKey(place) : '');
  const sent = useSent(textKey);
  const making = useCore((s) => !conversationId && s.making.has(textKey));
  // A draft makes one session: while its first message or note is on its way, what comes after it
  // waits.
  const held = making || (!conversationId && sent.some((note) => note.reason === null));
  /** The popover that is open, and the chip that it grows from. */
  const [picker, setPicker] = useState<{ kind: Chip; anchor: HTMLElement } | null>(null);
  /** Why the core did not take the last model or level, until he opens the popover again. */
  const [refusal, setRefusal] = useState<{ key: string; reason: string } | null>(null);
  /** What the core says of a choice that was not taken. It clears it. */
  const notTaken = useCore((s) => (s.draft ?? s.conversation)?.composer.refused);
  const why = refusal?.key === textKey ? refusal.reason : notTaken;
  /** The gateway's question on a change of the model, which needs his yes. */
  const asked = useCore((s) => s.conversation?.composer.confirm);
  /** That the last turn ran on another model. Anything about a choice comes first. */
  const fellBack = useCore((s) => s.conversation?.composer.fallback);
  const grey = why || (!asked && fellBack);
  const botId = place?.botId;
  // The composer does not say which levels its model has: the list does, also for a model that the
  // bot no longer offers.
  const everyModel = useMemo(
    () => ({ ...(conversationId ? { conversationId } : { botId }), inUse: modelId, all: true }),
    [conversationId, botId, modelId],
  );
  const offered = useAnswer<ModelList>('models', '', everyModel);
  const levels =
    offered.result?.groups.flatMap((group) => group.models).find((m) => m.id === modelId)
      ?.efforts ?? [];
  // A model without levels takes the effort popover with it.
  if (picker?.kind === 'effort' && !levels.length) setPicker(null);
  if (picker?.kind === 'approvals' && !approvals) setPicker(null);

  const tell = async (call: Call) => {
    const answer = await store.attempt(call);
    if ('result' in answer) return true;
    setRefusal({ key: textKey, reason: answer.reason });
    return false;
  };

  // A draft keeps a choice for its first message. A session takes it at once.
  const takeModel = ({ id, name, startEffort }: ModelOption) => {
    const another = id !== modelId;
    if (conversationId) {
      // The core brings back the effort that the model remembers.
      if (another) void tell({ method: 'setModel', params: { conversationId, modelId: id } });
      return;
    }
    const level = another ? startEffort : null;
    store.pickForDraft({ modelId: id, modelName: name, ...(level && { effort: level }) });
  };
  const takeLevel = (level: Effort) => {
    if (conversationId) {
      void tell({ method: 'setEffort', params: { conversationId, effort: level } });
    } else store.pickForDraft({ modelId, modelName: model!, effort: level });
  };
  const takeApproval = (choice: Approval) => {
    if (conversationId) {
      void tell({ method: 'setApproval', params: { conversationId, approval: choice } });
    } else store.approveForDraft(choice);
  };

  const draft = useSyncExternalStore(drafts.subscribe, () => drafts.get(textKey) ?? '');
  const [edit, setEdit] = useState({ id: editing?.id, text: editing?.text ?? '' });
  // Editing takes the field over. The draft waits underneath.
  if (edit.id !== editing?.id) setEdit({ id: editing?.id, text: editing?.text ?? '' });
  const text = editing ? edit.text : draft;
  const added = useAttached(textKey);
  const addNote = useAttachNote(textKey);
  /** The files of this message. Like the draft, they wait underneath while he edits. */
  const files = editing ? [] : added;
  /** A file is not all here yet: it can not be sent. */
  const reading = files.some((file) => file.base64 === null);
  const has = text.trim().length > 0 || files.length > 0;
  const field = useRef<HTMLTextAreaElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const picking = useRef<HTMLInputElement>(null);
  const take = useTake(textKey);
  /** The voice note has the composer. While he edits a queued message it waits underneath. */
  const voicing = !!take && !editing;

  const closePicker = () => {
    setPicker(null);
    field.current!.focus();
  };
  /** A press on a chip, and its key: opens its popover in place of the other, or closes it. */
  const toggle = (kind: Chip) => (event: React.MouseEvent<HTMLButtonElement>) => {
    if (picker?.kind === kind) return closePicker();
    setRefusal(null);
    setPicker({ kind, anchor: event.currentTarget });
  };

  const add = (chosen: File[]) => {
    attached.add(textKey, chosen);
    field.current?.focus();
  };
  const remove = (id: number) => {
    attached.remove(textKey, id);
    field.current!.focus();
  };
  const dropPane = useFileDrop(box, !editing && !voicing, add);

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

  const size = usePrefs(textSize);
  // The field is measured at the height of one line. Its box keeps its own height meanwhile, or the
  // conversation above would grow for that instant and the browser would scroll it back.
  useLayoutEffect(() => {
    const node = field.current;
    if (!node) return;
    const around = node.parentElement!;
    around.style.height = `${around.getBoundingClientRect().height}px`;
    node.style.height = 'auto';
    node.style.height = `${Math.min(node.scrollHeight, MAX_PX)}px`;
    around.style.height = '';
  }, [text, voicing, size]);

  // The field takes a free focus, also when it comes back after a voice note.
  useLayoutEffect(() => {
    const free = !document.activeElement || document.activeElement === document.body;
    if (editing || free) field.current?.focus();
  }, [editing, voicing]);

  // A cursor in the field of each draft that he opens.
  useLayoutEffect(() => {
    if (place) field.current?.focus();
  }, [place]);
  // After the two above: a card that asks for a value comes before them.
  const intoField = useValueFocus(field, asks, has || voicing);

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

  /**
   * The field empties at once. What the core refuses comes back, before what he typed since. A
   * message with files stays on its own row instead, as a voice note does.
   */
  const give = async (method: 'send' | 'queue') => {
    const value = text.trim();
    write('');
    const taking = attached.take(textKey);
    if (taking.length) {
      const route = filesRoute(store, conversationId);
      void sentList.add(textKey, { text: value, files: taking }, route.seen, route.give);
      return;
    }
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
      if (!held && !reading) await give('send');
    }
    else if (turn && conversationId) await store.send({ method: 'stop', params: { conversationId } });
  };

  const stops = turn && !has && !editing;
  let label = 'Send';
  if (stops) label = 'Stop';
  else if (editing) label = 'Save to the queue';
  else if (turn && files.length) label = 'Queue';
  else if (question && !files.length) label = 'Answer';
  else if (turn) label = 'Steer';

  let hint = '';
  if (editing) hint = 'Editing the queued message · ↵ saves it';
  else if (turn && files.length) hint = 'Files wait for the turn to end';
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
    <div className="composer" ref={box}>
      {dropPane &&
        createPortal(
          <div className="dropline" role="status">
            Drop to attach
          </div>,
          dropPane,
        )}
      {files.length > 0 && <ComposerFiles files={files} onRemove={remove} />}
      {addNote && !editing && (
        <p className="cnote" role="status">
          {addNote}
        </p>
      )}
      {asked && (
        <div className="cnote cask" role="status">
          <p>{asked.text}</p>
          <button
            type="button"
            className="qbtn"
            onClick={() => {
              setRefusal(null);
              field.current!.focus();
              void tell({ method: 'confirmModel', params: { conversationId: conversationId! } });
            }}
          >
            Use it
          </button>
        </div>
      )}
      {grey && (
        <p className="cnote" role="status">
          {grey}
        </p>
      )}
      <textarea
        ref={field}
        rows={1}
        aria-label="Message"
        data-composer=""
        placeholder={placeholder}
        value={text}
        onChange={(e) => write(e.target.value)}
        // A file that was added just now is not in `has` yet.
        onFocus={() => (editing || !attached.list(textKey).length) && intoField()}
        onPaste={(e) => {
          if (editing) return;
          const { clipboardData } = e;
          const words = clipboardData.getData('text/plain');
          const chosen = pasted([...clipboardData.files], words, new Date());
          if (!chosen.length) return;
          e.preventDefault();
          add(chosen);
        }}
        onKeyDown={(e) => {
          // Only a press of its own: one held to clear the text stops at the files.
          if (e.key === 'Backspace' && !text && files.length && !e.repeat) {
            e.preventDefault();
            return remove(files.at(-1)!.id);
          }
          // ↑ in an empty field edits the last queued message.
          const bare = !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey;
          if (e.key === 'ArrowUp' && bare && !text && !editing) {
            if (press('edit-queued')) e.preventDefault();
            return;
          }
          if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return;
          e.preventDefault();
          if (!(e.metaKey || e.ctrlKey) || files.length) void submit();
          else if (turn && has && !editing) void give('queue');
        }}
      />
      <div className="crow">
        <input
          type="file"
          multiple
          hidden
          ref={picking}
          onChange={(e) => {
            add([...e.target.files!]);
            // So that the same file can be picked again.
            e.target.value = '';
          }}
        />
        <button
          type="button"
          className="ib attach"
          aria-label="Attach a file"
          data-act="attach"
          title="Attach a file"
          disabled={!!editing}
          onClick={() => picking.current!.click()}
        >
          <Paperclip size={17} />
        </button>
        <button
          type="button"
          className="chip"
          title="Model"
          data-act="model"
          aria-haspopup="dialog"
          aria-expanded={picker?.kind === 'model'}
          onClick={toggle('model')}
        >
          {/* Until the gateway has listed its models there is none to name. */}
          <span className="cut">{model || 'Model'}</span>
          <ChevronDown size={13} />
        </button>
        {levels.length > 0 && (
          <button
            type="button"
            className="chip"
            data-kind="effort"
            title="Effort"
            data-act="effort"
            aria-haspopup="dialog"
            aria-expanded={picker?.kind === 'effort'}
            onClick={toggle('effort')}
          >
            <span>{EFFORT_LABEL[effort]}</span>
            <ChevronDown size={13} />
          </button>
        )}
        {approval && (
          <button
            type="button"
            className="chip"
            data-kind="approvals"
            title="Approvals"
            data-act="approvals"
            aria-haspopup="dialog"
            aria-expanded={picker?.kind === 'approvals'}
            onClick={toggle('approvals')}
          >
            {approval.choice === 'off' ? <ShieldOff size={13} /> : <Shield size={13} />}
            <span>{approval.label}</span>
            <ChevronDown size={13} />
          </button>
        )}
        {picker?.kind === 'model' && (
          <ModelPicker
            anchor={picker.anchor}
            conversationId={conversationId}
            botId={botId}
            modelId={modelId}
            effort={effort}
            onUse={takeModel}
            onClose={closePicker}
          />
        )}
        {picker?.kind === 'effort' && (
          <EffortPicker
            anchor={picker.anchor}
            model={model!}
            levels={levels}
            effort={effort}
            onUse={takeLevel}
            onClose={closePicker}
          />
        )}
        {picker?.kind === 'approvals' && approvals && (
          <ApprovalPicker
            anchor={picker.anchor}
            approvals={approvals}
            onUse={takeApproval}
            onClose={closePicker}
          />
        )}
        {/* One block, so that a row with no room for it takes it to a second line whole. */}
        <div className="cacts">
          <span className="khint">{hint}</span>
          {turn && !editing && !files.length && (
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
          {/* Voice and files do not go in one message. */}
          {!files.length && (
            <button
              type="button"
              className="ib"
              aria-label="Record a voice note"
              data-act="voice"
              title="Record a voice note"
              disabled={!!editing}
              onClick={() => void record()}
            >
              <Mic size={17} />
            </button>
          )}
          <button
            type="button"
            className={`send${stops ? ' stop' : ''}`}
            aria-label={label}
            title={`${label} (${stops ? 'Esc' : '↵'})`}
            aria-busy={making || undefined}
            disabled={!stops && (!has || held || reading)}
            onClick={() => {
              void submit();
              field.current!.focus();
            }}
          >
            <span className="send-c">
              {making ? (
                <span className="loading" aria-hidden="true" />
              ) : stops ? (
                <Square size={12} strokeWidth={2} />
              ) : (
                <ArrowUp size={17} strokeWidth={2} />
              )}
            </span>
          </button>
        </div>
      </div>
    </div>
  );
}
