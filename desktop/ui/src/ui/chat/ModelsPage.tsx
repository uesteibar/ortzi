// The models in the composer's drop-down: those that he keeps, or with "Edit list" every model with a
// checkbox, each under its provider. Which there are, their order and what each remembers is the
// core's to say.
import { Check, ChevronLeft, Search } from 'lucide-react';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { Effort, ModelList, ModelOption } from '../../core/types';
import { useCoreStore } from '../core';
import { composing } from '../keys';
import { useAnswer } from '../useAnswer';
import { useEscape } from '../useEscape';
import { EFFORT_LABEL } from './effort';

interface Props {
  /** `null` in the draft of a new session, which is for `botId`. */
  conversationId: string | null;
  botId: string | undefined;
  /** The model in use and its effort. */
  modelId: string;
  effort: Effort;
  onUse(model: ModelOption): void;
  /** None when there is nothing to go back to. */
  onBack: (() => void) | undefined;
}

export function ModelsPage({ conversationId, botId, modelId, effort, onUse, onBack }: Props) {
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

  const modelsOf = (list: ModelList | undefined) =>
    list?.groups.flatMap((group) => group.models) ?? [];
  const highlightIn = (models: ModelOption[], searched: string) => {
    const chosen = models.find((m) => m.id === moved);
    if (chosen) return chosen;
    if (searched) return models[0];
    return editing ? undefined : models.find((m) => m.id === modelId);
  };

  const rows = modelsOf(answer.result);
  const highlighted = highlightIn(rows, answer.query ?? '');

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
  useEscape(editing, () => edit(false));

  useLayoutEffect(() => {
    list.current!.scrollTop = 0;
  }, [answer.query, editing]);
  useEffect(() => {
    const row = list.current!.querySelector<HTMLElement>('.pm.sel');
    if (!row) return;
    // Its provider's heading stays at the top: the row stops under it.
    const heading = row.parentElement!.querySelector<HTMLElement>('.pm-h')!;
    row.style.scrollMarginTop = `${heading.offsetHeight}px`;
    row.scrollIntoView({ block: 'nearest' });
  }, [highlighted?.id]);

  const keep = (model: ModelOption) =>
    void store.send({ method: 'keepModel', params: { modelId: model.id, kept: !model.kept } });

  const move = (step: number) => {
    const at = highlighted ? rows.indexOf(highlighted) : -1;
    const next = rows[Math.max(0, Math.min(rows.length - 1, at + step))];
    if (next) setMoved(next.id);
  };

  /** ↵ uses what is in the field now, not what an older answer showed. */
  const enter = async () => {
    const now = modelsOf(await answer.current());
    const model = highlightIn(now, query);
    if (!model) return;
    if (editing) return keep(model);
    onUse(model);
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    const { key } = event;
    if (key === 'ArrowDown' || key === 'ArrowUp') {
      event.preventDefault();
      move(key === 'ArrowDown' ? 1 : -1);
    } else if (key === 'Enter' && !composing(event.nativeEvent)) {
      event.preventDefault();
      void enter();
    }
  };

  const row = (model: ModelOption) => {
    const at = rows.indexOf(model);
    const shared = {
      type: 'button',
      tabIndex: -1,
      id: `pm-${at}`,
      className: `pm${model === highlighted ? ' sel' : ''}`,
    } as const;
    const name = <span className="pmn">{model.name}</span>;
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
        onClick={() => onUse(model)}
      >
        <Check className="pm-check" size={14} strokeWidth={2} />
        {name}
        <span className="by">{held && EFFORT_LABEL[held]}</span>
      </button>
    );
  };

  const searches = editing ? 'Search all models' : 'Search models';
  return (
    <div className="cpage cm">
      <div className="pm-search">
        {onBack && !editing && (
          <button type="button" className="pm-back" aria-label="Back" onClick={onBack}>
            <ChevronLeft size={17} />
          </button>
        )}
        <label>
          {(!onBack || editing) && <Search size={15} />}
          <input
            ref={input}
            data-section="model"
            placeholder={searches}
            aria-label={searches}
            aria-controls="pm-list"
            aria-activedescendant={highlighted && `pm-${rows.indexOf(highlighted)}`}
            autoComplete="off"
            spellCheck={false}
            value={typed}
            onChange={(e) => write(e.target.value)}
            onKeyDown={onKeyDown}
          />
        </label>
      </div>
      <div
        className="pm-list"
        id="pm-list"
        role={editing ? 'group' : 'listbox'}
        aria-label="Models"
        // A list that scrolls would take the focus of Tab. The keys reach its rows from the field.
        tabIndex={-1}
        ref={list}
      >
        {answer.result?.groups.map((group) => (
          // Its own box, so that the heading leaves with the last of its models.
          <div key={group.id} role="group" aria-label={group.provider}>
            <div className="pm-h" aria-hidden="true">
              {group.provider}
            </div>
            {group.models.map(row)}
          </div>
        ))}
        {answer.result && !rows.length && (
          <p className="pm-empty">
            {answer.query ? 'No model matches.' : 'No model in the list.'}
          </p>
        )}
      </div>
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
  );
}
