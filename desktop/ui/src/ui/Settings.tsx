// Settings: a panel over the app with its few rows. On the Connect screen there is no gateway to
// leave, and in a browser nothing of the app.
import { Minus, PanelLeft, PanelRight, Plus } from 'lucide-react';
import { type CSSProperties, type ReactNode, useContext, useEffect, useRef, useState } from 'react';
import { askForUpdate, showNews, updates } from '../update/store';
import { chord } from './keys';
import { LeavingContext } from './leaving';
import { NotificationsSection } from './NotificationsSection';
import { type Prefs, setPrefs, usePrefs } from './prefs';
import { settings } from './screen';
import { SIZES, stepText, textSize } from './textSize';
import { useEscape } from './useEscape';

interface Choice<T> {
  value: T;
  label: string;
  icon: ReactNode;
}

const SIDES: readonly Choice<Prefs['side']>[] = [
  { value: 'left', label: 'Left', icon: <PanelLeft size={15} /> },
  { value: 'right', label: 'Right', icon: <PanelRight size={15} /> },
];

const STEPS: Record<string, number> = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 };

/** One of a few, all in sight. The arrows choose, as in any group of radio buttons. */
function Pick<T extends string>(props: {
  label: string;
  value: T;
  choices: readonly Choice<T>[];
  onPick(value: T): void;
}) {
  const { label, value, choices, onPick } = props;
  const at = choices.findIndex((choice) => choice.value === value);
  return (
    <div
      className="seg"
      role="radiogroup"
      aria-label={label}
      style={{ '--at': at, '--of': choices.length } as CSSProperties}
      onKeyDown={(event) => {
        const step = STEPS[event.key];
        if (!step) return;
        event.preventDefault();
        const next = (at + step + choices.length) % choices.length;
        onPick(choices[next]!.value);
        event.currentTarget.querySelectorAll('button')[next]!.focus();
      }}
    >
      {choices.map((choice) => (
        <button
          key={choice.value}
          type="button"
          role="radio"
          aria-checked={choice.value === value}
          tabIndex={choice.value === value ? 0 : -1}
          onClick={() => onPick(choice.value)}
        >
          {choice.icon}
          {choice.label}
        </button>
      ))}
    </div>
  );
}

function Row({ name, note, children }: { name: string; note?: string; children: ReactNode }) {
  return (
    <div className="set-r">
      <div className="set-n">
        <span className="cut">{name}</span>
        {note && <small>{note}</small>}
      </div>
      {children}
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title}>
      <h3>{title}</h3>
      {children}
    </section>
  );
}

function Layout() {
  const side = usePrefs((p) => p.side);
  const size = usePrefs(textSize);
  return (
    <Section title="Layout">
      <Row name="Sidebar">
        <Pick
          label="Sidebar"
          value={side}
          choices={SIDES}
          onPick={(value) => setPrefs(() => ({ side: value }))}
        />
      </Row>
      <Row name="Text size" note={`${chord('+')}  ${chord('−')}`}>
        <div className="stepper">
          <button
            type="button"
            className="ib"
            aria-label="Smaller text"
            disabled={size === SIZES[0]}
            onClick={() => stepText(-1)}
          >
            <Minus size={15} />
          </button>
          <output aria-label="Text size">{size}</output>
          <button
            type="button"
            className="ib"
            aria-label="Larger text"
            disabled={size === SIZES.at(-1)}
            onClick={() => stepText(1)}
          >
            <Plus size={15} />
          </button>
        </div>
      </Row>
    </Section>
  );
}

/** What the app is connected to, and the way out of it. */
function Gateway() {
  const leaving = useContext(LeavingContext);
  const [error, setError] = useState<string | null>(null);
  if (!leaving) return null;
  return (
    <Section title={leaving.demo ? 'Demo' : 'Gateway'}>
      <Row name={leaving.demo ? 'Made-up bots and sessions' : (leaving.address ?? '')}>
        <button
          type="button"
          className="btn btn-s"
          onClick={() => leaving.leave().catch((failure) => setError(String(failure)))}
        >
          {leaving.demo ? 'Leave the demo' : 'Disconnect'}
        </button>
      </Row>
      {error && (
        <p className="coreerr" role="alert">
          {error}
        </p>
      )}
    </Section>
  );
}

/** Only a build with the updater knows its releases. */
function About() {
  const { version } = updates.use();
  if (!version) return null;
  return (
    <Section title="About">
      <Row name={`Ortzi ${version}`}>
        <button type="button" className="btn btn-q" onClick={showNews}>
          What’s new
        </button>
        <button type="button" className="btn btn-s" onClick={() => void askForUpdate()}>
          Check for updates
        </button>
      </Row>
    </Section>
  );
}

const close = () => settings.set(false);

function Panel() {
  const dialog = useRef<HTMLDialogElement>(null);
  useEscape(true, close);
  useEffect(() => {
    const node = dialog.current!;
    const before = document.activeElement;
    node.showModal();
    node.focus();
    return () => {
      node.close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  return (
    <dialog
      className="sheet settings"
      ref={dialog}
      tabIndex={-1}
      aria-label="Settings"
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      // A press on what is around it. It does not move the focus, which goes back where it was.
      onPointerDown={(event) => {
        if (event.target !== dialog.current) return;
        event.preventDefault();
        close();
      }}
    >
      <div className="settings-in">
        <h2>Settings</h2>
        <div className="set">
          <Layout />
          <Gateway />
          <NotificationsSection />
          <About />
        </div>
      </div>
    </dialog>
  );
}

export const SettingsPanel = () => (settings.use() ? <Panel /> : null);
