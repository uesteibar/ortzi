// The popover of the model chip: the models that he keeps with the effort strip under them, and
// with "Edit list" every model with a checkbox. Which models, levels and efforts there are is the
// core's to say.
import { Check, Search } from 'lucide-react';
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { Effort, ModelList, ModelOption } from '../../core/types';
import { useCoreStore } from '../core';
import { useAnswer } from '../useAnswer';
import { useEscape } from '../useEscape';
import { EFFORT_LABEL } from './effort';

const HEADER_PX = 56;

interface Props {
  anchor: HTMLElement;
  /** `null` in the draft of a new session, which is for `botId`. */
  conversationId: string | null;
  botId: string | undefined;
  /** The model in use and its effort. */
  modelId: string;
  effort: Effort;
  /** Without a `level` the model comes with the effort that the core gives it. */
  onUse(model: ModelOption, level?: Effort): void;
  onClose(): void;
}

interface Group {
  label: string;
  models: ModelOption[];
}

export function ModelPicker(props: Props) {
  const { anchor, conversationId, botId, modelId, effort, onUse, onClose } = props;
  const store = useCoreStore();
  const [typed, setTyped] = useState('');
  const [editing, setEditing] = useState(false);
  /** The row that the keys chose. `null`: the model in use, or the first match of a search. */
  const [moved, setMoved] = useState<string | null>(null);
  /** The levels that ← → chose, by model. Nothing is told of them before it is used. */
  const [pending, setPending] = useState<Record<string, Effort>>({});
  const query = typed.trim();
  // A new session is no conversation: the core can not keep its model in the short list.
  const draft = conversationId === null;
  const scope = useMemo(
    () => ({ ...(draft ? { botId } : { conversationId }), all: draft || editing }),
    [draft, botId, conversationId, editing],
  );
  const answer = useAnswer<ModelList>('models', query, scope);

  const groupsOf = (list: ModelList | undefined, searched: string): Group[] => {
    if (!list) return [];
    if (searched) return [{ label: '', models: list.matches }];
    return list.groups
      .map(({ provider, models }) => ({
        label: provider,
        models:
          draft && !editing ? models.filter((m) => m.kept || m.id === modelId) : models,
      }))
      .filter((group) => group.models.length);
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
  const strip = editing ? undefined : highlighted;

  const levelOf = (model: ModelOption) =>
    pending[model.id] ?? (model.id === modelId ? effort : (model.startEffort ?? undefined));

  const element = useRef<HTMLDivElement>(null);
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

  useEffect(() => input.current!.focus(), []);

  // Above the chip when there is room, else below it.
  useLayoutEffect(() => {
    const node = element.current!;
    const chip = anchor.getBoundingClientRect();
    const above = chip.top - node.offsetHeight - 8 > HEADER_PX;
    node.style.left = `${Math.max(12, Math.min(chip.left, window.innerWidth - node.offsetWidth - 12))}px`;
    node.style.top = above ? '' : `${chip.bottom + 6}px`;
    node.style.bottom = above ? `${window.innerHeight - chip.top + 6}px` : '';
    node.style.transformOrigin = above ? '0 100%' : '0 0';
  });

  useLayoutEffect(() => {
    list.current!.scrollTop = 0;
  }, [answer.query, editing]);
  // Also when the strip changes its height under the list.
  useEffect(() => {
    list.current!.querySelector('.pm.sel')?.scrollIntoView({ block: 'nearest' });
  }, [highlighted?.id, strip?.efforts.length]);

  const choose = (model: ModelOption, level?: Effort) => {
    onClose();
    onUse(model, level);
  };
  const keep = (model: ModelOption) =>
    void store.send({ method: 'keepModel', params: { modelId: model.id, kept: !model.kept } });

  const move = (step: number) => {
    const at = highlighted ? rows.indexOf(highlighted) : -1;
    const next = rows[Math.max(0, Math.min(rows.length - 1, at + step))];
    if (next) setMoved(next.id);
  };
  const moveLevel = (model: ModelOption, step: number) => {
    const level = levelOf(model);
    const at = level ? model.efforts.indexOf(level) : -1;
    const next = model.efforts[Math.max(0, Math.min(model.efforts.length - 1, at + step))]!;
    setPending((all) => ({ ...all, [model.id]: next }));
  };

  /** ↵ uses what is in the field now, not what an older answer showed. */
  const enter = async () => {
    const now = groupsOf(await answer.current(), query).flatMap((group) => group.models);
    const model = highlightIn(now, query);
    if (!model) return;
    if (editing) return keep(model);
    // The model in use keeps its effort unless he moved it.
    if (model.id === modelId) return choose(model, pending[model.id]);
    choose(model, model.efforts.length ? levelOf(model) : undefined);
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    const { key } = event;
    if (key === 'ArrowDown' || key === 'ArrowUp') {
      event.preventDefault();
      move(key === 'ArrowDown' ? 1 : -1);
    } else if (key === 'ArrowLeft' || key === 'ArrowRight') {
      // With text in the field they move its caret.
      if (typed || !strip?.efforts.length) return;
      event.preventDefault();
      moveLevel(strip, key === 'ArrowRight' ? 1 : -1);
    } else if (key === 'Enter' && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void enter();
    }
  };

  /** A press must not take the focus from the search field. */
  const stay = (event: React.MouseEvent) => event.preventDefault();

  const row = (model: ModelOption) => {
    const at = rows.indexOf(model);
    const shared = {
      type: 'button',
      tabIndex: -1,
      id: `pm-${at}`,
      className: `pm${model === highlighted ? ' sel' : ''}`,
      onMouseDown: stay,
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
    const remembered = model.lastEffort ? EFFORT_LABEL[model.lastEffort] : '';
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
        <span className="by">{answer.query ? model.provider : remembered}</span>
      </button>
    );
  };

  return createPortal(
    <>
      <div className="scrim" onClick={onClose} />
      <div
        className="pop"
        data-kind="model"
        ref={element}
        role="dialog"
        aria-label="Model and effort"
      >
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
          onMouseDown={stay}
          ref={list}
        >
          {groups.map((group) => (
            <Fragment key={group.label}>
              {group.label && <div className="pm-h">{group.label}</div>}
              {group.models.map(row)}
            </Fragment>
          ))}
          {answer.result && !rows.length && (
            <p className="pm-empty">{answer.query ? 'No model matches.' : 'No model in the list.'}</p>
          )}
        </div>
        {strip && (
          <div className="pm-effort">
            {strip.efforts.length ? (
              <>
                <div className="pm-effort-h">
                  <span className="cut">Effort · {strip.name}</span>
                  {!typed && (
                    <span aria-hidden="true">
                      <kbd>←</kbd> <kbd>→</kbd>
                    </span>
                  )}
                </div>
                <div className="seg" role="group" aria-label="Effort">
                  {strip.efforts.map((level) => (
                    <button
                      type="button"
                      tabIndex={-1}
                      key={level}
                      aria-pressed={level === levelOf(strip)}
                      onMouseDown={stay}
                      onClick={() => choose(strip, level)}
                    >
                      {EFFORT_LABEL[level]}
                    </button>
                  ))}
                </div>
              </>
            ) : (
              <p className="pm-none">{strip.name} has no effort levels.</p>
            )}
          </div>
        )}
        <div className="pm-foot">
          <span className="grow">
            {editing ? (
              'Checked models show in the list'
            ) : (
              <button type="button" onMouseDown={stay} onClick={() => edit(true)}>
                Edit list
              </button>
            )}
          </span>
          {editing ? (
            <button type="button" onMouseDown={stay} onClick={() => edit(false)}>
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
