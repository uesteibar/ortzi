// A new session before its first message: an empty chat for one place.
import { draftKey } from '../../core/store';
import { useCore } from '../core';
import { Avatar } from '../Avatar';
import { dragStrip } from '../frame';
import { usePrefs } from '../prefs';
import { HeadSign } from '../ReturnSign';
import { hasColumn } from '../roster';
import { Toggle } from './ChatHead';
import { Composer } from './Composer';
import { ConnectionLine } from './ConnectionLine';
import { Sentence } from './Sentence';
import { useSent } from './sent';
import { SentRow } from './SentRow';

export function DraftPane() {
  const place = useCore((s) => s.draft?.place);
  const has = useCore((s) => {
    const bot = s.roster?.bots.find((b) => b.id === s.draft?.place.botId);
    return !!bot && hasColumn(bot);
  });
  const closed = usePrefs((p) => !!(place && p.closed[place.botId]));
  const right = usePrefs((p) => p.side === 'right');
  const key = place ? draftKey(place) : '';
  const sent = useSent(key);
  const making = useCore((s) => s.making.has(key));
  if (!place) return null;
  const held = making || sent.some((note) => note.reason === null);
  const { botId, botName, face } = place;
  const toggle = has && <Toggle botId={botId} name={botName} off={closed} />;

  return (
    <main className="main">
      <ConnectionLine />
      <header className="chead" {...dragStrip}>
        {!right && toggle}
        <span className={`hface${toggle && !right ? '' : ' lone'}`}>
          <Avatar face={face} size={24} />
        </span>
        <div className="ctitle">
          <h1 className="ct">New session</h1>
          <HeadSign />
        </div>
        {right && toggle}
      </header>
      <div className="scroll">
        <div className="tr">
          <div className="opening">
            <Sentence place={place} />
            {!sent.length && <p className="hint">The session starts with your first message.</p>}
          </div>
          {sent.length > 0 && (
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
