// A new session before its first message: an empty chat for one place.
import { ChevronDown } from 'lucide-react';
import { draftKey } from '../../core/store';
import { useCore } from '../core';
import { Face } from '../Face';
import { usePrefs } from '../prefs';
import { hasSessions } from '../roster';
import { finder } from '../screen';
import { Toggle } from './ChatHead';
import { Composer } from './Composer';
import { ConnectionLine } from './ConnectionLine';
import { SentRow } from './SentRow';
import { useSent } from './voice';

export function DraftPane() {
  const place = useCore((s) => s.draft?.place);
  const has = useCore((s) => {
    const bot = s.roster?.bots.find((b) => b.id === s.draft?.place.botId);
    return !!bot && hasSessions(bot);
  });
  const closed = usePrefs((p) => !!(place && p.closed[place.botId]));
  const key = place ? draftKey(place) : '';
  const sent = useSent(key);
  const making = useCore((s) => s.making.has(key));
  if (!place) return null;
  const held = making || sent.some((note) => note.reason === null);
  const { botId, projectId, botName, face, label } = place;

  return (
    <main className="main">
      <ConnectionLine />
      <header className="chead">
        {has && <Toggle botId={botId} name={botName} off={closed} />}
        <span className={`hface${has ? '' : ' lone'}`}>
          <Face face={face} size={24} />
        </span>
        <div className="ctitle">
          <h1 className="ct">New session</h1>
          <button
            type="button"
            className="pchip"
            aria-haspopup="dialog"
            aria-label={`Starts in ${label}. Change the place`}
            title="Change the place"
            onClick={() => finder.set({ mode: 'places', textFrom: { botId, projectId } })}
          >
            <span className="cut">{label}</span>
            <ChevronDown size={13} />
          </button>
        </div>
      </header>
      <div className="scroll">
        <div className="tr">
          {sent.length ? (
            <div className="waits">
              {sent.map((note) => (
                <SentRow
                  key={note.id}
                  note={note}
                  textKey={key}
                  conversationId={null}
                  held={held}
                />
              ))}
            </div>
          ) : (
            <p className="blank">The session starts with your first message.</p>
          )}
        </div>
      </div>
      <div className="foot">
        <div className="foot-in">
          <Composer key={key} conversationId={null} editing={null} onEdited={() => {}} />
        </div>
      </div>
    </main>
  );
}
