// Looking for a release and installing it on his press: the state behind the line, the panel and
// "What's new". All of it is off in a build that has no updater.
import changelog from '../../../../changelog.json';
import { value } from '../ui/screen';
import { releasesBetween, type Release } from './versions';

export interface Offer {
  version: string;
  /** The changelog of the new release. */
  releases: Release[];
}

/** The app's updater. */
export interface Updater {
  check(): Promise<Offer | null>;
  /** Downloads the release that the last check found, installs it and restarts the app. */
  install(): Promise<void>;
  /** He chose "Check for updates…" in the menu. */
  onAsked(ask: () => void): void;
  /** How much of the download is here, `null` when its size is not known. */
  onProgress(show: (percent: number | null) => void): void;
}

export type Panel =
  | { kind: 'checking' }
  | { kind: 'current' }
  | { kind: 'unchecked'; reason: string }
  /** `unsent`: the restart would lose something. `null` while that is not known. */
  | {
      kind: 'offer';
      unsent: boolean | null;
      installing: boolean;
      percent: number | null;
      failed: string | null;
    }
  | { kind: 'news'; releases: readonly Release[] };

interface UpdateState {
  /** The version of this app. Empty in a build without an updater. */
  version: string;
  offer: Offer | null;
  /** He pressed "Later": the line is gone until the next start. */
  later: boolean;
  panel: Panel | null;
}

/** The changelog that this app was built with. */
export const BUILT_IN: readonly Release[] = changelog.releases;

const EVERY_MS = 6 * 60 * 60 * 1000;
/** How often the clock is read: a timer of hours would not count the time a Mac was asleep. */
const TICK_MS = 10 * 60 * 1000;
const SEEN_KEY = 'ortzi.seenVersion';

export const updates = value<UpdateState>({
  version: '',
  offer: null,
  later: false,
  panel: null,
});

let updater: Updater;
let hasUnsent: () => Promise<boolean>;

const change = (next: Partial<UpdateState>) => updates.set({ ...updates.get(), ...next });
const showing = () => updates.get().panel;
const installing = () => {
  const panel = showing();
  return panel?.kind === 'offer' && panel.installing;
};
const reasonOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** "What's new", once, at the first start of a newer version. */
function newsAfterUpdate(version: string): Panel | null {
  const seen = localStorage.getItem(SEEN_KEY);
  localStorage.setItem(SEEN_KEY, version);
  if (!seen) return null;
  const releases = releasesBetween(BUILT_IN, seen, version);
  return releases.length ? { kind: 'news', releases } : null;
}

/** A failure here is not said: he did not ask. */
async function lookQuietly() {
  try {
    const offer = await updater.check();
    if (!installing()) change({ offer });
  } catch {
    // The next look may work, and "Check for updates…" says why this one does not.
  }
}

/** Looks now and every six hours from now on. `unsent`: what a restart would lose. */
export function startUpdates(to: Updater, version: string, unsent: () => Promise<boolean>) {
  updater = to;
  hasUnsent = unsent;
  change({ version, panel: newsAfterUpdate(version) });
  updater.onAsked(() => void askForUpdate());
  updater.onProgress((percent) => {
    const panel = showing();
    if (panel?.kind === 'offer' && panel.installing) change({ panel: { ...panel, percent } });
  });
  let looked = 0;
  const look = () => {
    looked = Date.now();
    void lookQuietly();
  };
  setInterval(() => {
    if (Date.now() - looked >= EVERY_MS) look();
  }, TICK_MS);
  look();
}

export async function openOffer() {
  const panel: Panel = {
    kind: 'offer',
    unsent: null,
    installing: false,
    percent: null,
    failed: null,
  };
  change({ panel });
  const unsent = await hasUnsent();
  if (showing() === panel) change({ panel: { ...panel, unsent } });
}

/** "Check for updates…": whatever comes of it is said, also that nothing is new. */
export async function askForUpdate() {
  if (installing()) return;
  change({ panel: { kind: 'checking' } });
  // He may close the panel before the answer is here. Then it stays closed.
  const waiting = () => showing()?.kind === 'checking';
  try {
    const offer = await updater.check();
    change({ offer, later: updates.get().later && !offer });
    if (!waiting()) return;
    if (offer) await openOffer();
    else change({ panel: { kind: 'current' } });
  } catch (error) {
    if (waiting()) change({ panel: { kind: 'unchecked', reason: reasonOf(error) } });
  }
}

export async function install() {
  const panel = showing();
  if (panel?.kind !== 'offer' || panel.installing) return;
  const started = { ...panel, installing: true, percent: null, failed: null };
  change({ panel: started });
  try {
    await updater.install();
  } catch (error) {
    change({ panel: { ...panel, failed: reasonOf(error) } });
  }
}

export function later() {
  change({ later: true, panel: null });
}

/** A download cannot be walked away from: the app restarts at its end. */
export function closePanel() {
  if (!installing()) change({ panel: null });
}

export function showNews() {
  change({ panel: { kind: 'news', releases: BUILT_IN } });
}
