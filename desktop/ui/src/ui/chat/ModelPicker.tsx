// The popover of the model chip: search, the models, and the effort below them.
import { Check, Search } from 'lucide-react';
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { Effort, ModelList, ModelOption } from '../../core/types';
import { useAnswer } from '../useAnswer';
import { useEscape } from '../useEscape';
import { EFFORT_LABEL, EFFORT_LEVELS } from './effort';

const HEADER_PX = 56;

interface Props {
  anchor: HTMLElement;
  /** Whose models it lists: the bot of the conversation, or in a draft the bot. */
  conversationId: string | null;
  botId: string | undefined;
  modelId: string;
  effort: Effort;
  onModel(model: ModelOption): void;
  onEffort(effort: Effort): void;
  onClose(): void;
}

/** One row. The same model can be in Recent and under its provider. */
interface Row {
  model: ModelOption;
  by: boolean;
}

function groupsOf(list: ModelList | undefined, query: string) {
  if (!list) return [];
  const rows = (models: ModelOption[], by: boolean): Row[] => models.map((model) => ({ model, by }));
  if (query) return [{ label: '', rows: rows(list.matches, true) }];
  return [
    { label: 'Recent', rows: rows(list.recent, true) },
    ...list.groups.map((group) => ({ label: group.provider, rows: rows(group.models, false) })),
  ].filter((group) => group.rows.length > 0);
}

export function ModelPicker(props: Props) {
  const { anchor, conversationId, botId, modelId, effort, onModel, onEffort, onClose } = props;
  const [typed, setTyped] = useState('');
  /** -1 is no row: nothing is highlighted until he types or moves. */
  const [selected, setSelected] = useState(-1);
  const query = typed.trim();
  const scope = useMemo(
    () => (conversationId ? { conversationId } : { botId }),
    [conversationId, botId],
  );
  const answer = useAnswer<ModelList>('models', query, scope);
  const groups = groupsOf(answer.result, answer.query ?? '');
  const rows = groups.flatMap((group) => group.rows);
  const at = Math.min(selected, rows.length - 1);

  const element = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  const write = (value: string) => {
    setTyped(value);
    setSelected(value.trim() ? 0 : -1);
  };
  // Esc clears the query first, and then closes.
  useEscape(true, () => (typed ? write('') : onClose()));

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
  }, [answer.query]);
  useEffect(() => {
    list.current!.querySelector('.pm.sel')?.scrollIntoView({ block: 'nearest' });
  }, [at]);

  const pick = (model: ModelOption | undefined) => {
    if (!model) return;
    onModel(model);
    onClose();
  };

  const onKeyDown = async (event: React.KeyboardEvent) => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      setSelected(Math.max(0, Math.min(rows.length - 1, at + step)));
    } else if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
      event.preventDefault();
      pick(groupsOf(await answer.current(), query).flatMap((group) => group.rows)[at]?.model);
    }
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
            placeholder="Search models"
            aria-label="Search models"
            autoComplete="off"
            spellCheck={false}
            value={typed}
            onChange={(e) => write(e.target.value)}
            onKeyDown={(e) => void onKeyDown(e)}
          />
        </label>
        <div className="pm-list" role="listbox" aria-label="Models" ref={list}>
          {groups.map((group) => (
            <Fragment key={group.label}>
              {group.label && <div className="pm-h">{group.label}</div>}
              {group.rows.map((row) => {
                const mine = rows.indexOf(row);
                return (
                  <button
                    type="button"
                    tabIndex={-1}
                    className={`pm${mine === at ? ' sel' : ''}`}
                    role="option"
                    aria-selected={row.model.id === modelId}
                    key={row.model.id}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => pick(row.model)}
                  >
                    <span className="pmn cut">{row.model.name}</span>
                    <span className="by">{row.by ? row.model.provider : ''}</span>
                    <Check size={16} strokeWidth={2} />
                  </button>
                );
              })}
            </Fragment>
          ))}
          {answer.query && !rows.length && <p className="empty">No model matches “{answer.query}”</p>}
        </div>
        <div className="effort">
          <span>
            {/* The control has no button for a level it does not offer: the name says it. */}
            {EFFORT_LEVELS.includes(effort) ? 'Effort' : `Effort · ${EFFORT_LABEL[effort]}`}
          </span>
          <div className="seg" role="group" aria-label="Effort">
            {EFFORT_LEVELS.map((level) => (
              <button
                type="button"
                key={level}
                aria-pressed={level === effort}
                onClick={() => onEffort(level)}
              >
                {EFFORT_LABEL[level]}
              </button>
            ))}
          </div>
        </div>
      </div>
    </>,
    document.body,
  );
}
