// Column 1: a rail of faces (default) or a list of tall bot rows. It never holds sessions.
import { Menu, Plus, Search } from 'lucide-react';
import { useCore } from '../core';
import { chord } from '../keys';
import { setPrefs, usePrefs } from '../prefs';
import { BotRow } from './BotRow';
import { NeedsYou } from './NeedsYou';
import { RailCard } from './RailCard';
import { useRailCard } from './useRailCard';

export const toggleBots = () => setPrefs((p) => ({ bots: p.bots === 'rail' ? 'list' : 'rail' }));

export function BotColumn() {
  const bots = useCore((s) => s.roster?.bots);
  const rail = usePrefs((p) => p.bots) === 'rail';
  const { card, handlers, hide } = useRailCard();

  return (
    <nav className="col1" aria-label="Bots" data-column="bots">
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
        {/* The finder and the new session come in a later task. Their places are drawn. */}
        <button type="button" className="searchbtn" aria-label="Search" disabled>
          <Search size={rail ? 18 : 15} />
          <span>Search</span>
          <kbd>{chord('K')}</kbd>
        </button>
        <button type="button" className="ib" aria-label="New session in a place you pick" disabled>
          <Plus size={18} />
        </button>
      </div>
      <NeedsYou rail={rail} />
      <section className="sec" aria-label="Bots">
        {!rail && <h2 className="sec-h">Bots</h2>}
        {bots?.map((bot, index) => (
          <BotRow key={bot.id} bot={bot} index={index} rail={rail} card={handlers} />
        ))}
      </section>
      {rail && card && <RailCard card={card} />}
    </nav>
  );
}
