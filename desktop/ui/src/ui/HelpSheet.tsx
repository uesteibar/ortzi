// The help sheet of `?` and ⌘/: every key, the group of where he is first.
import { useEffect, useRef } from 'react';
import { type Command, COMMANDS, type GroupId, GROUPS, MOD } from './keymap';
import { help } from './screen';
import { useEscape } from './useEscape';

/** The key caps of a command, and the word between two ways. */
export function Caps({ command }: { command: Command }) {
  return (
    <span className="caps">
      {command.keys?.map((way, at) => (
        <span className="caps" key={way.join()}>
          {at > 0 && <span className="caps-or">or</span>}
          {way.map((cap) => (
            <kbd className="cap" key={cap}>
              {cap}
            </kbd>
          ))}
        </span>
      ))}
      {command.note && <span className="caps-or">{command.note}</span>}
    </span>
  );
}

function Sheet({ here }: { here: GroupId }) {
  const panel = useRef<HTMLDivElement>(null);
  useEscape(true, () => help.set(null));
  // What had the focus gets it back, however the sheet was closed.
  useEffect(() => {
    const before = document.activeElement;
    panel.current!.focus();
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  const groups = [...GROUPS].sort((a, b) => Number(b.id === here) - Number(a.id === here));
  return (
    <div className="help">
      <div className="help-bg" onClick={() => help.set(null)} />
      <div
        className="help-p"
        role="dialog"
        aria-modal="true"
        aria-label="Keyboard shortcuts"
        ref={panel}
        tabIndex={-1}
        // Nothing behind the sheet takes the focus.
        onKeyDown={(e) => e.key === 'Tab' && e.preventDefault()}
      >
        <header>
          <h2>Keyboard shortcuts</h2>
          <span>
            ? to open · esc to close · also in {MOD} K as “shortcuts”
          </span>
        </header>
        <div className="help-cols">
          {groups.map((group) => (
            <section key={group.id} className={group.id === here ? 'here' : undefined}>
              <h3>
                {group.title}
                {group.id === here && <span> · where you are</span>}
              </h3>
              {COMMANDS.filter((c) => c.group === group.id).map((c) => (
                <div className="help-r" key={c.id}>
                  <span>{c.label}</span>
                  <Caps command={c} />
                </div>
              ))}
            </section>
          ))}
        </div>
      </div>
    </div>
  );
}

export function HelpSheet() {
  const here = help.use();
  return here && <Sheet here={here} />;
}
