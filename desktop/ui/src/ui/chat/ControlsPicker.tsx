// The composer's one drop-down: the models that he keeps (with "Edit list" every model with a
// checkbox), the effort of the one in use and the approvals. Which there are, what each model
// remembers and which choices can be taken is the core's to say. It stays open while he chooses.
import { Check, Search } from 'lucide-react';
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { Approval, Approvals, Effort, ModelList, ModelOption } from '../../core/types';
import { useCoreStore } from '../core';
import { useAnswer } from '../useAnswer';
import { useEscape } from '../useEscape';
import { Choices } from './Choices';
import { EFFORT_LABEL } from './effort';
import { useByChip } from './useByChip';

/** A part of the drop-down, each with its key. */
export type Section = 'model' | 'effort' | 'approvals';

/** Where ⇥ stops: one place in each part, and each button around them. */
const STOPS =
  '.pm-notes button, .pm-search input, .pm-pills [tabindex="0"], .pm-foot button';

/** Gives the keys to a part of the open drop-down. False when it has them, or is not there. */
export function focusSection(section: Section): boolean {
  const part = document.querySelector(`.pop [data-section="${section}"]`);
  if (!part || part.contains(document.activeElement)) return false;
  part.querySelector<HTMLElement>('input, [tabindex="0"]')!.focus();
  return true;
}

interface Props {
  anchor: HTMLElement;
  /** The part that has the keys when it opens. */
  section: Section;
  /** `null` in the draft of a new session, which is for `botId`. */
  conversationId: string | null;
  botId: string | undefined;
  /** The model in use, its effort and the levels that it has. */
  modelId: string;
  effort: Effort;
  levels: Effort[];
  /** `null` until the settings are read. */
  approvals: Approvals | null | undefined;
  /** What the composer says above its field, which the drop-down covers. */
  asked: string | undefined;
  said: string | undefined;
  onConfirm(): void;
  onUse(model: ModelOption): void;
  onLevel(level: Effort): void;
  onApproval(choice: Approval): void;
  onClose(): void;
}

interface Group {
  label: string;
  models: ModelOption[];
}

export function ControlsPicker(props: Props) {
  const { anchor, section, conversationId, botId, modelId, effort, levels, approvals } = props;
  const { asked, said, onConfirm, onUse, onLevel, onApproval, onClose } = props;
  const store = useCoreStore();
  const [typed, setTyped] = useState('');
  const [editing, setEditing] = useState(false);
  /** The row that the keys chose. `null`: the model in use, or the first match of a search. */
  const [moved, setMoved] = useState<string | null>(null);
  const query = typed.trim();
  const draft = conversationId === null;
  // A new session is no conversation: it names its bot and the model that it holds.
  const scope = useMemo(
    () => ({ ...(draft ? { botId, inUse: modelId } : { conversationId }), all: editing }),
    [draft, botId, modelId, conversationId, editing],
  );
  const answer = useAnswer<ModelList>('models', query, scope);

  const groupsOf = (list: ModelList | undefined, searched: string): Group[] => {
    if (!list) return [];
    if (searched) return [{ label: '', models: list.matches }];
    return list.groups.map(({ provider, models }) => ({ label: provider, models }));
  };
  const highlightIn = (models: ModelOption[], searched: string) => {
    const chosen = models.find((m) => m.id === moved);
    if (chosen) return chosen;
    if (searched) return models[0];
    return editing ? undefined : models.find((m) => m.id === modelId);
  };

  const groups = groupsOf(answer.result, answer.query ?? '');
  const rows = groups.flatMap((group) => group.models);
  const highlighted = highlightIn(rows, answer.query ?? '');

  const element = useByChip(anchor);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  const write = (value: string) => {
    setTyped(value);
    setMoved(null);
  };
  const edit = (on: boolean) => {
    setEditing(on);
    write('');
    // The keys are heard in the field: Tab may have taken the focus to the foot.
    input.current!.focus();
  };
  useEscape(true, () => (editing ? edit(false) : onClose()));

  useEffect(() => {
    const at = element.current!.querySelector<HTMLElement>(`[data-section="${section}"] [tabindex="0"]`);
    (at ?? input.current!).focus();
    // Both stay as they were when it opened: a later key moves the keys with `focusSection`.
  }, [element, section]);

  useLayoutEffect(() => {
    list.current!.scrollTop = 0;
  }, [answer.query, editing]);
  useEffect(() => {
    list.current!.querySelector('.pm.sel')?.scrollIntoView({ block: 'nearest' });
  }, [highlighted?.id]);

  const choose = (model: ModelOption) => {
    setMoved(model.id);
    onUse(model);
  };
  const keep = (model: ModelOption) =>
    void store.send({ method: 'keepModel', params: { modelId: model.id, kept: !model.kept } });

  const move = (step: number) => {
    const at = highlighted ? rows.indexOf(highlighted) : -1;
    const next = rows[Math.max(0, Math.min(rows.length - 1, at + step))];
    if (next) setMoved(next.id);
  };

  /** ↵ uses what is in the field now, not what an older answer showed. */
  const enter = async () => {
    const now = groupsOf(await answer.current(), query).flatMap((group) => group.models);
    const model = highlightIn(now, query);
    if (!model) return;
    if (editing) return keep(model);
    choose(model);
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    const { key } = event;
    if (key === 'ArrowDown' || key === 'ArrowUp') {
      event.preventDefault();
      move(key === 'ArrowDown' ? 1 : -1);
    } else if (key === 'Enter' && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void enter();
    }
  };

  /** ⇥ goes from part to part. Nothing behind the drop-down takes the focus. */
  const onTab = (event: React.KeyboardEvent) => {
    if (event.key !== 'Tab') return;
    event.preventDefault();
    const stops = [...element.current!.querySelectorAll<HTMLElement>(STOPS)];
    const at = stops.findIndex((stop) => {
      const group = stop.closest('[role="radiogroup"]');
      return group ? group.contains(document.activeElement) : stop === document.activeElement;
    });
    const step = event.shiftKey ? -1 : 1;
    stops[(at + step + stops.length) % stops.length]!.focus();
  };

  // What explains the approvals: why a choice cannot be taken, else what the one in use means.
  const why = (
    approvals?.rows.find((r) => r.disabled) ??
    approvals?.rows.find((r) => r.choice === approvals.current)
  )?.detail;

  const row = (model: ModelOption) => {
    const at = rows.indexOf(model);
    const shared = {
      type: 'button',
      tabIndex: -1,
      id: `pm-${at}`,
      className: `pm${model === highlighted ? ' sel' : ''}`,
    } as const;
    const name = <span className="pmn cut">{model.name}</span>;
    if (editing) {
      return (
        <button
          {...shared}
          key={model.id}
          role="checkbox"
          aria-checked={model.kept}
          aria-label={model.name}
          onClick={() => keep(model)}
        >
          <span className="pm-box">{model.kept && <Check size={11} strokeWidth={3} />}</span>
          {name}
          <span className="by">{answer.query ? model.provider : ''}</span>
        </button>
      );
    }
    // A draft has chosen nothing yet, so its own level stands for the model that it holds.
    const held = draft && model.id === modelId && model.efforts.length ? effort : model.lastEffort;
    return (
      <button
        {...shared}
        key={model.id}
        role="option"
        aria-selected={model.id === modelId}
        onClick={() => choose(model)}
      >
        <Check className="pm-check" size={14} strokeWidth={2} />
        {name}
        <span className="by">{answer.query ? model.provider : held && EFFORT_LABEL[held]}</span>
      </button>
    );
  };

  return createPortal(
    <>
      <div className="scrim" onClick={onClose} />
      <div
        className="pop"
        data-kind="controls"
        data-typing=""
        ref={element}
        role="dialog"
        aria-label="Model, effort and approvals"
        // A press must not take the focus, and the keys with it, from where they are.
        onMouseDown={(e) => !(e.target instanceof HTMLInputElement) && e.preventDefault()}
        onKeyDown={onTab}
      >
        {(asked || said) && (
          // The composer says these to a screen reader: here they are only shown.
          <div className="pm-notes">
            {asked && (
              <div className="cnote cask">
                <p>{asked}</p>
                <button
                  type="button"
                  className="qbtn"
                  onClick={() => {
                    input.current!.focus();
                    onConfirm();
                  }}
                >
                  Use it
                </button>
              </div>
            )}
            {said && <p className="cnote">{said}</p>}
          </div>
        )}
        <div className="pm-models" data-section="model">
          <label className="pm-search">
            <Search size={15} />
            <input
              ref={input}
              placeholder={editing ? 'Search all models' : 'Search models'}
              aria-label={editing ? 'Search all models' : 'Search models'}
              aria-controls="pm-list"
              aria-activedescendant={highlighted && `pm-${rows.indexOf(highlighted)}`}
              autoComplete="off"
              spellCheck={false}
              value={typed}
              onChange={(e) => write(e.target.value)}
              onKeyDown={onKeyDown}
            />
          </label>
          <div
            className="pm-list"
            id="pm-list"
            role={editing ? 'group' : 'listbox'}
            aria-label="Models"
            // A list that scrolls would take the focus of Tab. The keys reach its rows from the field.
            tabIndex={-1}
            ref={list}
          >
            {groups.map((group) => (
              <Fragment key={group.label}>
                {group.label && <div className="pm-h">{group.label}</div>}
                {group.models.map(row)}
              </Fragment>
            ))}
            {answer.result && !rows.length && (
              <p className="pm-empty">
                {answer.query ? 'No model matches.' : 'No model in the list.'}
              </p>
            )}
          </div>
        </div>
        {levels.length > 0 && (
          <Choices
            section="effort"
            label="Effort"
            choices={levels.map((level) => ({ value: level, label: EFFORT_LABEL[level] }))}
            current={effort}
            onTake={onLevel}
          />
        )}
        {approvals && (
          <Choices
            section="approvals"
            label={approvals.title}
            choices={approvals.rows.map(({ choice, label, disabled }) => ({
              value: choice,
              label,
              disabled,
            }))}
            current={approvals.current}
            why={why}
            onTake={onApproval}
          />
        )}
        <div className="pm-foot">
          <span className="grow">
            {editing ? (
              'Checked models show in the list'
            ) : (
              <button type="button" onClick={() => edit(true)}>
                Edit list
              </button>
            )}
          </span>
          {editing ? (
            <button type="button" onClick={() => edit(false)}>
              Done
            </button>
          ) : (
            <span>
              <kbd>↵</kbd> use <kbd>esc</kbd>
            </span>
          )}
        </div>
      </div>
    </>,
    document.body,
  );
}
