// Enter sends. While a turn runs, Enter steers and Queue is the second choice, and with
// nothing typed the send button is Stop. Under a card that waits for him, Enter only sends: the
// core then queues the text, or takes it as the answer to a question. Files are never a steer:
// during a turn the core queues them, as it does a skill or a command.
import {
  ArrowUp,
  ChevronDown,
  ListPlus,
  Mic,
  Paperclip,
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
  Fitting,
  ModelList,
  ModelOption,
  QueuedMessage,
} from '../../core/types';
import { showToast } from '../archive';
import { useCore, useCoreStore } from '../core';
import { openControls, press } from '../keymap';
import { chord, composing } from '../keys';
import { usePrefs } from '../prefs';
import { approvalsAwaited } from '../screen';
import { textSize } from '../textSize';
import { useAnswer } from '../useAnswer';
import { useEscape } from '../useEscape';
import { attached, type Fit, pasted, useAttached, useAttachNote } from './attached';
import { Fold } from '../Fold';
import { T2_MS } from '../motion';
import { Swap } from '../Swap';
import { ComposerFiles } from './ComposerFiles';
import { type Controls, ControlsPicker, type Section } from './ControlsPicker';
import { drafts } from './drafts';
import { EFFORT_LABEL } from './effort';
import { ProviderMark } from './ProviderMark';
import { Recording } from './Recording';
import { sentList, useSent } from './sent';
import { filesRoute, startSession, voiceRoute } from './sentNotes';
import { useSlash } from './SlashList';
import { useFileDrop } from './useFileDrop';
import { useValueFocus } from './useValueFocus';
import { useTake, voiceNotes } from './voice';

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
  const takesNoSteer = useCore((s) => !!s.conversation?.composer.waits);
  const model = useCore((s) => (s.draft ?? s.conversation)?.composer.modelName);
  const effort = useCore((s) => (s.draft ?? s.conversation)?.composer.effort ?? 'high');
  // Until the core has read the settings there is nothing to show.
  const approvals = useCore((s) => (s.draft ?? s.conversation)?.composer.approvals);
  const approval = approvals?.rows.find((row) => row.choice === approvals.current);
  const modelId = useCore((s) => (s.draft ?? s.conversation)?.composer.modelId ?? '');
  /** Who serves the model. */
  const provider = useCore((s) => (s.draft ?? s.conversation)?.composer.provider);
  const question = useCore((s) => s.conversation?.request?.type === 'question');
  /** The card that asks for a value. */
  const asks = useCore((s) => {
    const request = s.conversation?.request;
    if (request?.type === 'secret' || request?.type === 'login') return request.id;
    if (request?.type === 'connection' && request.phase !== 'connecting' && request.fields.length > 0) {
      return `${request.id}:${request.attempt}`;
    }
    return undefined;
  });
  const folded = useCore((s) => s.conversation?.requestFolded ?? false);
  const place = useCore((s) => s.draft?.place);
  const textKey = conversationId ?? (place ? draftKey(place) : '');
  const sent = useSent(textKey);
  const making = useCore((s) => !conversationId && s.making.has(textKey));
  // A draft makes one session: while its first message or note is on its way, what comes after it
  // waits.
  const held = making || (!conversationId && sent.some((note) => note.reason === null));
  const awaited = approvalsAwaited.useIs(conversationId ?? '');
  // The page that he asked for before it could be read.
  useEffect(() => {
    if (!awaited || !approvals) return;
    approvalsAwaited.set(null);
    openControls('approvals');
  }, [awaited, approvals]);
  /** The open drop-down: the chip that it grows from and the part that it opened on. */
  const [picker, setPicker] = useState<{ anchor: HTMLElement; section: Section } | null>(null);
  const controls = useRef<Controls>(null);
  /** Why the core did not take the last choice, until he opens the drop-down or chooses again. */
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

  const tell = async (call: Call) => {
    const answer = await store.attempt(call);
    if ('result' in answer) return true;
    setRefusal({ key: textKey, reason: answer.reason });
    return false;
  };

  // A draft keeps a choice for its first message. A session takes it at once.
  const takeModel = ({ id, name, startEffort, sign }: ModelOption) => {
    setRefusal(null);
    const another = id !== modelId;
    if (conversationId) {
      // The core brings back the effort that the model remembers.
      if (another) void tell({ method: 'setModel', params: { conversationId, modelId: id } });
      return;
    }
    const level = another ? startEffort : null;
    const choice = { modelId: id, modelName: name, provider: sign };
    store.pickForDraft({ ...choice, ...(level && { effort: level }) });
  };
  const takeLevel = async (level: Effort) => {
    setRefusal(null);
    if (conversationId) {
      return tell({ method: 'setEffort', params: { conversationId, effort: level } });
    }
    // He may have gone to another draft before the keys of the slider rested.
    store.pickForDraft({ modelId, modelName: model!, provider, effort: level }, place);
    return true;
  };
  const takeApproval = (choice: Approval) => {
    setRefusal(null);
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
  /**
   * A press on the chip, and the three keys, which name their part on it: opens the drop-down,
   * moves to the part, or closes it.
   */
  const toggle = (event: React.MouseEvent<HTMLButtonElement>) => {
    const section = event.currentTarget.dataset.section as Section | undefined;
    if (picker) {
      if (section && controls.current!.show(section)) return;
      return closePicker();
    }
    setRefusal(null);
    setPicker({ anchor: event.currentTarget, section: section ?? 'effort' });
  };

  const confirmModel = () => {
    setRefusal(null);
    void tell({ method: 'confirmModel', params: { conversationId: conversationId! } });
  };

  const fit: Fit = async (held, added) => {
    const answer = await store.attempt<Fitting>({ method: 'fitFiles', params: { held, added } });
    if ('reason' in answer) throw new Error(answer.reason);
    return answer.result;
  };
  const add = (chosen: File[]) => {
    attached.add(textKey, chosen, fit);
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
  const intoField = useValueFocus(field, asks, has || voicing, folded);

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

  const slash = useSlash({
    textKey,
    text: editing ? null : text,
    conversationId,
    botId,
    over: box,
    onComplete: (value) => {
      write(value);
      field.current!.focus();
    },
    onSend: () => void submit(),
  });
  /** Under a card nothing waits for this: the turn does. */
  const waits = turn && !editing && (slash.waits || (has && takesNoSteer));
  const queues = turn && (files.length > 0 || waits);

  const stops = turn && !has && !editing;
  let label = 'Send';
  if (stops) label = 'Stop';
  else if (editing) label = 'Save to the queue';
  else if (queues) label = 'Queue';
  else if (question && !files.length) label = 'Answer';
  else if (turn) label = 'Steer';

  let hint = '';
  if (editing) hint = 'Editing the queued message · ↵ saves it';
  else if (turn && files.length) hint = 'Files wait for the turn to end';
  else if (waits) hint = 'Waits for the turn to end';
  else if (turn && has) hint = `↵ steer · ${chord('↵')} queue`;

  let placeholder = `Message ${botName}`;
  if (question) placeholder = 'Another answer';
  else if (turn) placeholder = `Steer ${botName} while it works`;

  // Everything that the chip says, also what it cuts, and what it does not write: who serves the
  // model and how its chat is approved.
  const chipSays = [
    model ? `Model ${model}` : 'Model',
    provider && `provider ${provider.name}`,
    levels.length > 0 && `effort ${EFFORT_LABEL[effort]}`,
    approval && `approvals ${approval.label}`,
  ]
    .filter(Boolean)
    .join(', ');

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
      <Fold open={files.length > 0} ms={T2_MS}>
        <ComposerFiles files={files} onRemove={remove} />
      </Fold>
      <Fold open={!!addNote && !editing} ms={T2_MS}>
        <p className="cnote" role="status">
          {addNote}
        </p>
      </Fold>
      <Fold open={!!asked} ms={T2_MS}>
        {asked && (
          <div className="cnote cask" role="status">
            <p>{asked.text}</p>
            <button
              type="button"
              className="qbtn"
              onClick={() => {
                field.current!.focus();
                confirmModel();
              }}
            >
              Use it
            </button>
          </div>
        )}
      </Fold>
      <Fold open={!!grey} ms={T2_MS}>
        <p className="cnote" role="status">
          {grey}
        </p>
      </Fold>
      {slash.list}
      <textarea
        ref={field}
        rows={1}
        aria-label="Message"
        {...slash.field}
        data-composer=""
        placeholder={placeholder}
        value={text}
        onChange={(e) => write(e.target.value)}
        // A file that was added just now is not in `has` yet.
        onFocus={() => {
          slash.onFocus();
          if (editing || !attached.list(textKey).length) intoField();
        }}
        onBlur={slash.onBlur}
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
          if (slash.onKeyDown(e)) return;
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
          if (e.key !== 'Enter' || e.shiftKey || composing(e.nativeEvent)) return;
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
          title="Model, effort and approvals"
          aria-label={chipSays}
          data-act="model"
          // The parts that the drop-down has, for their keys.
          data-effort={levels.length ? '' : undefined}
          data-approvals={approvals ? '' : undefined}
          aria-haspopup="dialog"
          aria-expanded={!!picker}
          onClick={toggle}
        >
          {provider && <ProviderMark sign={provider} />}
          {/* Until the gateway has listed its models there is none to name. */}
          {/* One run of text: in a narrow row it is cut from its end, the effort first. */}
          <span className="cut">
            <span className="mdl">{model || 'Model'}</span>
            {levels.length > 0 && <span className="lvl"> {EFFORT_LABEL[effort]}</span>}
          </span>
          <ChevronDown size={13} />
        </button>
        {picker && (
          <ControlsPicker
            ref={controls}
            anchor={picker.anchor}
            section={picker.section}
            conversationId={conversationId}
            botId={botId}
            modelId={modelId}
            modelName={model || 'Model'}
            effort={effort}
            levels={levels}
            approvals={approvals}
            asked={asked?.text}
            said={grey || undefined}
            onConfirm={confirmModel}
            onUse={takeModel}
            onLevel={takeLevel}
            onApproval={takeApproval}
            onClose={closePicker}
          />
        )}
        <span className="grow" />
        <span className={waits ? 'khint says' : 'khint'}>{hint}</span>
        {turn && !editing && !queues && (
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
            <Swap name={making ? 'making' : stops ? 'stop' : 'send'}>
              {making ? (
                <span className="loading" aria-hidden="true" />
              ) : stops ? (
                <Square size={12} strokeWidth={2} />
              ) : (
                <ArrowUp size={17} strokeWidth={2} />
              )}
            </Swap>
          </span>
        </button>
      </div>
    </div>
  );
}
