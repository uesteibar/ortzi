// The subagents that a bot started at one place of the conversation: a row for each, and over a
// group of them one line, into which it closes when the last is over.
import { Check, ChevronRight, Minus, X } from 'lucide-react';
import { memo, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Item, Subagent } from '../../core/types';
import { elapsed } from '../format';
import { Mark } from '../Mark';
import { useNow } from '../useNow';
import { Said } from './Parts';
import { Fold } from '../Fold';

type Group = Extract<Item['body'], { type: 'subagents' }>;

const runs = ({ subagents }: Group) => subagents.some((one) => one.state === 'running');
/** Only a group that is over closes into its line. */
const closes = (body: Group) => body.line !== null && !runs(body);

/**
 * What he has open, after a press on `id`: a row, or the line of a group. `within` is the item of
 * a row. With a row open in it, a group that runs counts as opened, so its end does not close it.
 */
export function toggled(was: ReadonlySet<string>, id: string, within?: Item): Set<string> {
  const next = new Set(was);
  if (!next.delete(id)) next.add(id);
  if (within?.body.type === 'subagents' && !closes(within.body)) {
    if (within.body.subagents.some((one) => next.has(one.id))) next.add(within.id);
    else next.delete(within.id);
  }
  return next;
}

/** The words of an end that is not simply a good one. */
const ENDS: Partial<Record<Subagent['state'], string>> = {
  failed: 'Failed',
  stopped: 'Stopped',
  ended: 'Ended',
};

const joined = (parts: (string | null | undefined)[], by: string) => parts.filter(Boolean).join(by);

function StateSign({ state }: Pick<Subagent, 'state'>) {
  return (
    <span className="ag-s" data-state={state} aria-hidden="true">
      <span className="ag-w">
        <Mark mark={state === 'running' ? 'working' : 'none'} />
      </span>
      {state === 'finished' && <Check size={15} />}
      {state === 'failed' && <X size={15} />}
      {(state === 'stopped' || state === 'ended') && <Minus size={15} />}
    </span>
  );
}

interface RowProps {
  itemId: string;
  subagent: Subagent;
  open: boolean;
  onPress(): void;
}

function SubagentRow({ itemId, subagent, open, onPress }: RowProps) {
  const { goal, task, state, startedMs, endedMs, found, parts } = subagent;
  const running = state === 'running';
  const time = useNow((now) => {
    const end = endedMs ?? (running ? now : null);
    return end === null ? '' : elapsed(startedMs, end);
  });
  return (
    <div className="ag">
      <button
        type="button"
        className="ag-r"
        aria-expanded={open}
        // A time that counts would be read again and again.
        aria-label={joined([goal, state, running ? null : time], ', ')}
        onClick={onPress}
      >
        <StateSign state={state} />
        <span className="ag-g">{goal}</span>
        <span className="ag-t">{joined([ENDS[state], time], ' · ')}</span>
        <ChevronRight size={13} />
      </button>
      <Fold open={open} className="peer-body ag-b">
        {found === null ? (
          <p className="ag-d">{task}</p>
        ) : (
          <Said itemId={itemId} body={{ markdown: found, parts }} />
        )}
      </Fold>
    </div>
  );
}

interface Props {
  item: Item;
  body: Group;
  opened: ReadonlySet<string>;
  toggle(id: string, within?: Item): void;
}

export function Subagents({ item, body, opened, toggle }: Props) {
  const { line, tookMs, subagents } = body;
  const folds = closes(body);
  const shown = !folds || opened.has(item.id);
  const head = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  // The focus of a row that the line takes in goes to the line.
  useLayoutEffect(() => {
    if (!shown && list.current!.contains(document.activeElement)) {
      head.current!.focus({ preventScroll: true });
    }
  }, [shown]);
  return (
    <div className="ags">
      {folds ? (
        <button
          type="button"
          className="ags-h"
          aria-expanded={shown}
          ref={head}
          onClick={() => toggle(item.id)}
        >
          {joined([line, tookMs === null ? null : elapsed(0, tookMs)], ' · ')}
          <ChevronRight size={13} />
        </button>
      ) : (
        line !== null && <p className="ags-h">{line}</p>
      )}
      <div className="ags-l" data-open={shown} ref={list} inert={!shown}>
        <div>
          {subagents.map((one) => (
            <SubagentRow
              key={one.id}
              itemId={item.id}
              subagent={one}
              open={opened.has(one.id)}
              onPress={() => toggle(one.id, item)}
            />
          ))}
        </div>
      </div>
    </div>
  );
}

/** Says each end once, also of a row that is out of sight. The rows themselves are not live. */
export const SubagentNews = memo(function SubagentNews({ items }: { items: readonly Item[] }) {
  const ran = useRef<ReadonlySet<string>>(new Set());
  const [news, setNews] = useState('');
  useEffect(() => {
    const all = items.flatMap(({ body }) => (body.type === 'subagents' ? body.subagents : []));
    const over = all.filter((one) => one.state !== 'running' && ran.current.has(one.id));
    if (over.length) setNews(over.map((one) => `Subagent ${one.state}: ${one.goal}`).join('. '));
    ran.current = new Set(all.filter((one) => one.state === 'running').map((one) => one.id));
  }, [items]);
  return (
    <p className="unseen" aria-live="polite" aria-atomic="true">
      {news}
    </p>
  );
});
