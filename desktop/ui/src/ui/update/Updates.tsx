// The one panel of updates: an offer, the answer to "Check for updates…", and "What's new". A
// modal `<dialog>`, so it also covers Connect and takes the keys.
import { useEffect, useRef, type ReactNode } from 'react';
import { closePanel, install, later, updates, type Offer, type Panel } from '../../update/store';
import { releasesBetween, type Release } from '../../update/versions';
import { useEscape } from '../useEscape';

function Notes({ releases }: { releases: readonly Release[] }) {
  return (
    <div className="notes">
      {releases.map((release) => (
        <section key={release.version}>
          <h3>{release.version}</h3>
          <ul>
            {release.changes.map((change) => (
              <li key={change.title}>
                <b>{change.title}</b> {change.text}
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

function Close() {
  return (
    <div className="sheet-f">
      <button type="button" className="btn btn-s" onClick={closePanel}>
        Close
      </button>
    </div>
  );
}

type Offering = Extract<Panel, { kind: 'offer' }>;

function Offered({ panel, offer, mine }: { panel: Offering; offer: Offer; mine: string }) {
  const { installing, percent, failed, unsent } = panel;
  return (
    <>
      <Notes releases={releasesBetween(offer.releases, mine, offer.version)} />
      {unsent && !installing && (
        <p className="sheet-warn">
          You have something that is not sent: a text, a file, a voice note or a queued message.
          The restart loses it.
        </p>
      )}
      {failed && (
        <p className="coreerr" role="alert">
          {failed}
        </p>
      )}
      {installing ? (
        <div className="sheet-f" role="status">
          {percent !== null && <progress max={100} value={percent} aria-label="Download" />}
          <span>
            {percent === null || percent < 100 ? 'Downloading' : 'Installing'}
            {percent !== null && percent < 100 ? ` · ${percent}%` : '…'}
          </span>
        </div>
      ) : (
        <div className="sheet-f">
          <button type="button" className="btn btn-s" onClick={later}>
            Later
          </button>
          <button
            type="button"
            className="btn btn-p"
            disabled={unsent === null}
            onClick={() => void install()}
          >
            Update and restart
          </button>
        </div>
      )}
    </>
  );
}

function Said({ children }: { children: ReactNode }) {
  return (
    <>
      <p role="status">{children}</p>
      <Close />
    </>
  );
}

function Sheet({ panel }: { panel: Panel }) {
  const { offer, version } = updates.use();
  const dialog = useRef<HTMLDialogElement>(null);
  useEscape(true, closePanel);
  useEffect(() => {
    const node = dialog.current!;
    const before = document.activeElement;
    node.showModal();
    return () => {
      node.close();
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);

  const title =
    panel.kind === 'offer'
      ? `Update ${offer?.version}`
      : panel.kind === 'news'
        ? 'What’s new'
        : 'Updates';
  return (
    <dialog
      className="sheet"
      ref={dialog}
      aria-label={title}
      // The panel is closed by its state, not by the browser.
      onCancel={(event) => {
        event.preventDefault();
        closePanel();
      }}
    >
      <h2>{title}</h2>
      {panel.kind === 'offer' && offer && <Offered panel={panel} offer={offer} mine={version} />}
      {panel.kind === 'news' && (
        <>
          <Notes releases={panel.releases} />
          <Close />
        </>
      )}
      {panel.kind === 'checking' && <p role="status">Checking for updates…</p>}
      {panel.kind === 'current' && <Said>Ortzi {version} is the newest version.</Said>}
      {panel.kind === 'unchecked' && <Said>The check failed: {panel.reason}</Said>}
    </dialog>
  );
}

export function Updates() {
  const { panel } = updates.use();
  return panel && <Sheet panel={panel} />;
}
