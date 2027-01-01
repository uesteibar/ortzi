// What is used of the quota of each AI provider. Each limit is a tally: twenty strokes, and one comes
// on for each 5 % that is used. The core counts them, and says which of them are coloured.
import { useEffect, useId, useState } from 'react';
import type { QuotaBlock } from '../../../../../core/bindings/ts/QuotaBlock';
import type { QuotaLevel } from '../../../../../core/bindings/ts/QuotaLevel';
import type { QuotaLimit } from '../../../../../core/bindings/ts/QuotaLimit';
import { Avatar } from '../Avatar';
import { useCore, useCoreStore } from '../core';
import { clock, resets } from '../format';
import { useNow } from '../useNow';

const STROKES = 20;
const STROKE_STEP = 6;
/** The most bars in the meter. */
const BARS = 6;
const BAR_STEP = 5;
const BAR_WIDTH = 3;
const METER_HEIGHT = 16;
/** What is used never reads as nothing. */
const LOWEST_BAR = 3;

const NO_READING = 'No reading';
/** A face of a bot, on the line of the provider. */
const FACE = 18;

const coloured = (level: QuotaLevel) => (level === 'plain' ? undefined : level);

function Limit({ limit }: { limit: QuotaLimit }) {
  const { name, used, strokes, low, level, out, resetsMs } = limit;
  const time = useNow((now) => (resetsMs === null ? '' : resets(resetsMs, now)));
  return (
    <div
      className="ql"
      data-low={low || undefined}
      data-level={coloured(level)}
      data-out={out || undefined}
      role="img"
      aria-label={`${name}: ${used} % used${time && `, resets ${time}`}`}
    >
      <span className="cut">{name}</span>
      <svg className="strokes" viewBox="0 0 118 12" aria-hidden>
        {Array.from({ length: STROKES }, (_, i) => (
          <rect
            key={i}
            x={i * STROKE_STEP}
            width="2.5"
            height="12"
            rx="1.25"
            data-on={i < strokes || undefined}
          />
        ))}
      </svg>
      <output>{used}%</output>
      <time>{time}</time>
    </div>
  );
}

function noteOf({ state, note, noteUntilMs }: QuotaBlock, now: number): string {
  if (note) return noteUntilMs === null ? note : `${note} until ${resets(noteUntilMs, now)}`;
  if (state.type === 'old') return `read at ${clock(state.readMs)}`;
  if (state.type === 'reading') return 'Reading…';
  return state.type === 'none' ? NO_READING : '';
}

function Block({ block }: { block: QuotaBlock }) {
  const { name, account, faces, moreFaces, state, limits } = block;
  const note = useNow((now) => noteOf(block, now));
  const [named, setNamed] = useState(false);
  const names = useId();
  return (
    <section
      className="q"
      aria-label={account ? `${name}, ${account}` : name}
      data-old={state.type === 'old' || undefined}
    >
      <h3>
        <b>{name}</b>
        {account && faces.length > 0 ? (
          <button
            type="button"
            className="faces"
            aria-label={account}
            title={account}
            aria-expanded={named}
            aria-controls={named ? names : undefined}
            onClick={() => setNamed(!named)}
          >
            {faces.map((face, i) => (
              <Avatar key={i} face={face} size={FACE} />
            ))}
            {moreFaces > 0 && <span className="more">+{moreFaces}</span>}
          </button>
        ) : (
          account && <span className="cut">{account}</span>
        )}
        {note && <small>{note}</small>}
      </h3>
      {named && faces.length > 0 && (
        <p className="q-names" id={names}>
          {account}
        </p>
      )}
      {limits.map((limit, i) => (
        <Limit key={i} limit={limit} />
      ))}
    </section>
  );
}

export function Tally({ blocks }: { blocks: readonly QuotaBlock[] }) {
  const store = useCoreStore();
  useEffect(() => void store.attempt({ method: 'refreshQuota', params: {} }), [store]);
  return (
    <>
      <div className="ql qh">
        <span>Quota</span>
        {blocks.some((block) => block.limits.length) && (
          <>
            <output>used</output>
            <time>resets</time>
          </>
        )}
      </div>
      {blocks.length ? (
        blocks.map((block) => <Block key={block.id} block={block} />)
      ) : (
        <p className="q-none">No reading yet.</p>
      )}
    </>
  );
}

/** One bar for each login, as high as what is used of its tightest limit. */
export function Meter({ blocks }: { blocks: readonly QuotaBlock[] }) {
  const shown = blocks.slice(0, BARS);
  return (
    <svg className="meter" width={shown.length * BAR_STEP - 2} height={METER_HEIGHT} aria-hidden>
      {shown.map(({ id, used, level, state }, i) => {
        const x = i * BAR_STEP;
        if (used === null) return <circle key={id} cx={x + 1.5} cy={METER_HEIGHT - 1.5} r="1.5" />;
        const height = used && Math.max(LOWEST_BAR, (used / 100) * METER_HEIGHT);
        return (
          <g key={id}>
            <rect x={x} width={BAR_WIDTH} height={METER_HEIGHT} rx="1.5" />
            <rect
              data-used={state.type}
              data-level={coloured(level)}
              x={x}
              y={METER_HEIGHT - height}
              width={BAR_WIDTH}
              height={height}
              rx="1.5"
            />
          </g>
        );
      })}
    </svg>
  );
}

/** The meter, read aloud. */
export function said(blocks: readonly QuotaBlock[]): string {
  const block = ({ name, account, used }: QuotaBlock) =>
    `${name}${account ? ` ${account}` : ''} ${used === null ? NO_READING.toLowerCase() : `${used} % used`}`;
  return `Quota. ${blocks.map(block).join(', ')}`;
}

export const useQuota = () => useCore((s) => s.roster?.quota) ?? [];
