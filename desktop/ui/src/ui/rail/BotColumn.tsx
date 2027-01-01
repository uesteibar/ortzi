// Column 1: a rail of faces (default) or a list of tall bot rows. It never holds sessions.
import { Menu, Plus, Search } from 'lucide-react';
import { useContext, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useCore } from '../core';
import { TopStrip } from '../frame';
import { chord, shiftChord } from '../keys';
import { LeavingContext } from '../leaving';
import { setPrefs, usePrefs } from '../prefs';
import { play, reducedMotion } from '../motion';
import { finder, signedIn } from '../screen';
import { UpdateLine } from '../update/UpdateLine';
import { BotRow } from './BotRow';
import { NeedsYou } from './NeedsYou';
import { OrtziMark } from './OrtziMark';
import { Pinned } from './Pinned';
import { Quota } from './Quota';
import { RailCard } from './RailCard';
import { useRailCard } from './useRailCard';
import { useSlide } from './useSlide';

export const toggleBots = () => setPrefs((p) => ({ bots: p.bots === 'rail' ? 'list' : 'rail' }));

const ARRIVE_MS = 240;
const NEXT_MS = 40;
/** All of them are in within 0.6 s: the rest come with this one. */
const LAST_AT = 9;
const RISE: Keyframe[] = [
  { opacity: 0, transform: 'translateY(6px)' },
  { opacity: 1, transform: 'none' },
];

/**
 * After a sign-in, the first bots come in one after the other, then their signs open. At a start
 * with the last list nothing moves. Gives whether the signs wait.
 */
function useArrival(list: React.RefObject<HTMLElement | null>, count: number) {
  const signs = signedIn.use();
  const [hushed, setHushed] = useState(() => signs && !reducedMotion());
  const timer = useRef<number>(undefined);
  // Not when `signs` goes: the signs open all the same.
  useEffect(() => () => clearTimeout(timer.current), []);
  useLayoutEffect(() => {
    if (!signs || !count) return;
    signedIn.set(false);
    if (reducedMotion()) return;
    const rows = list.current!.querySelectorAll('[data-bot]');
    rows.forEach((row, at) => play(row, RISE, ARRIVE_MS, { id: 'arrive', delay: Math.min(at, LAST_AT) * NEXT_MS }));
    const landed = Math.min(rows.length - 1, LAST_AT) * NEXT_MS + ARRIVE_MS;
    timer.current = window.setTimeout(() => setHushed(false), landed);
  }, [signs, count, list]);
  return hushed;
}

export function BotColumn() {
  const bots = useCore((s) => s.roster?.bots);
  const pinned = useCore((s) => !!s.roster?.pinned.length);
  const shape = usePrefs((p) => p.bots);
  const rail = shape === 'rail';
  const list = useRef<HTMLElement>(null);
  // The heading over the bots comes and goes with the pins, and moves them all at once.
  useSlide(list, bots?.map((bot) => bot.id).join(' ') ?? '', `${shape} ${pinned}`);
  const hushed = useArrival(list, bots?.length ?? 0);
  const { card, handlers, hide } = useRailCard();
  const leaving = useContext(LeavingContext);

  return (
    <nav className="col1" aria-label="Bots" data-column="bots">
      <TopStrip className="winbar" />
      <div className="c1top">
        <button
          type="button"
          className="ib"
          aria-pressed={!rail}
          aria-label={rail ? 'Show the bots as a list' : 'Show the bots as faces only'}
          title={`${rail ? 'Show names' : 'Faces only'} (${chord('B')})`}
          onClick={() => {
            hide();
            toggleBots();
          }}
        >
          <Menu size={18} />
        </button>
        <button
          type="button"
          className="searchbtn"
          aria-label="Search"
          title={`Search (${chord('K')})`}
          onClick={() => finder.set({ mode: 'search' })}
        >
          <Search size={rail ? 18 : 15} />
          <span>Search</span>
          <kbd>{chord('K')}</kbd>
        </button>
        <button
          type="button"
          className="ib"
          aria-haspopup="dialog"
          aria-label="New session in a place you pick"
          title={`New session in… (${shiftChord('N')})`}
          onClick={() => finder.set({ mode: 'places' })}
        >
          <Plus size={18} />
        </button>
      </div>
      <NeedsYou rail={rail} />
      <Pinned rail={rail} />
      <section className="sec" aria-label="Bots" ref={list}>
        {/* Alone in the column, the bots need no heading. */}
        {!rail && pinned && <h2 className="sec-h">Bots</h2>}
        {bots?.map((bot, index) => (
          <BotRow key={bot.id} bot={bot} index={index} rail={rail} card={handlers} hushed={hushed} />
        ))}
      </section>
      <div className="c1foot">
        <UpdateLine rail={rail} />
        <div className="footrow">
          <Quota />
          {leaving && <OrtziMark />}
        </div>
      </div>
      {rail && card && <RailCard card={card} />}
    </nav>
  );
}
