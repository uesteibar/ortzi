// The voice notes of each composer, kept off the screen as typed text is (`drafts.ts`): they outlive
// a change of conversation. The one in the composer is a `Take`; only the composer on screen records.
// One that he sent is in the sent list (`sent.ts`) until the core has it.
import { useSyncExternalStore } from 'react';
import type { VoiceNote } from '../../core/types';
import { openMicrophone, type Audio, type Recorder } from './recorder';
import { createSentList, sentList, type Outcome, type Sent, type SentVoice } from './sent';

export type { Outcome };
export type SentNote = Sent<SentVoice>;

export const LIMIT_SECONDS = 300;
/** How often the input level is read: one bar of the waveform each time. */
const TICK_MS = 100;
export const BARS = 210;

const NO_MICROPHONE = 'No microphone found';
const MICROPHONE_REFUSED = 'Ortzi cannot use the microphone';
/** The `name` of the web's error for a machine without one. */
const NOT_FOUND = 'NotFoundError';

export interface Take {
  /** `waiting`: stopped, for him to send or discard. */
  phase: 'recording' | 'waiting';
  /** Its length so far. */
  seconds: number;
  /** The last input levels, 0 to 1, the newest at the end. */
  levels: readonly number[];
}

type Give = (voice: VoiceNote) => Promise<Outcome>;

/** A note as the core takes it, once the recorder has given its sound. */
const voiced = (give: Give) => async (sent: Sent) => {
  const note = sent as SentNote;
  return give({ ...(await note.audio), seconds: note.seconds });
};

interface Entry {
  take: Take;
  recorder: Recorder;
  startedAt: number;
  ticker?: ReturnType<typeof setInterval>;
  /** Set once it has stopped. */
  audio?: Promise<Audio>;
}

export function createVoiceNotes(open: () => Promise<Recorder>, list = createSentList()) {
  const entries = new Map<string, Entry>();
  /** The microphones that he asked for and does not have yet. */
  const asked = new Map<string, symbol>();
  const listeners = new Set<() => void>();

  const tell = () => {
    for (const listener of listeners) listener();
  };

  function update(entry: Entry, next: Partial<Take>) {
    entry.take = { ...entry.take, ...next };
    tell();
  }

  const elapsed = ({ startedAt }: Entry) =>
    Math.min(LIMIT_SECONDS, Math.floor((Date.now() - startedAt) / 1000));

  function stop(entry: Entry): Promise<Audio> {
    if (entry.audio) return entry.audio;
    clearInterval(entry.ticker);
    entry.audio = entry.recorder.stop();
    update(entry, { phase: 'waiting', seconds: elapsed(entry) });
    return entry.audio;
  }

  function tick(entry: Entry) {
    const levels = [...entry.take.levels.slice(1 - BARS), entry.recorder.level()];
    update(entry, { seconds: elapsed(entry), levels });
    if (entry.take.seconds >= LIMIT_SECONDS) void stop(entry);
  }

  function discard(key: string) {
    asked.delete(key);
    const entry = entries.get(key);
    if (!entry) return;
    clearInterval(entry.ticker);
    if (!entry.audio) entry.recorder.cancel();
    entries.delete(key);
    tell();
  }

  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    get: (key: string): Take | undefined => entries.get(key)?.take,
    /** Is a note being recorded, or waiting to be sent? */
    any: () => entries.size > 0,
    discard,

    /** Records. Gives the sentence to show when there is no microphone to record with. */
    async start(key: string): Promise<string | null> {
      if (entries.has(key) || asked.has(key)) return null;
      const ticket = Symbol();
      asked.set(key, ticket);
      let recorder: Recorder | undefined;
      let failure: string | null = null;
      try {
        recorder = await open();
      } catch (error) {
        const missing = (error as Error).name === NOT_FOUND;
        failure = missing ? NO_MICROPHONE : MICROPHONE_REFUSED;
      }
      // Its composer may have left while he was asked.
      if (asked.get(key) !== ticket) {
        recorder?.cancel();
        return null;
      }
      asked.delete(key);
      if (!recorder) return failure;
      const take: Take = { phase: 'recording', seconds: 0, levels: [] };
      const entry: Entry = { take, recorder, startedAt: Date.now() };
      entry.ticker = setInterval(() => tick(entry), TICK_MS);
      entries.set(key, entry);
      tell();
      return null;
    },

    /** The composer of `key` left the screen: nothing records unseen, and what was said stays. */
    leave(key: string) {
      asked.delete(key);
      const entry = entries.get(key);
      if (entry) void stop(entry);
    },

    /** A draft changed its place, or became a session. A note on its way stays where it was sent. */
    move(from: string, to: string) {
      if (from === to) return;
      list.move(from, to);
      const entry = entries.get(from);
      if (!entry) return;
      discard(to);
      entries.delete(from);
      entries.set(to, entry);
      tell();
    },

    /** What `key` sent and the core has not taken, in the order of sending. */
    sent: (key: string) => list.list(key) as readonly SentNote[],

    /** Takes the recording from the composer at once, and hands it to `give`. */
    async send(key: string, seen: ReadonlySet<string>, give: Give) {
      const entry = entries.get(key);
      if (!entry) return;
      const audio = stop(entry);
      entries.delete(key);
      tell();
      const seconds = Math.max(1, entry.take.seconds);
      await list.add(key, { seconds, audio }, seen, voiced(give));
    },

    /** Sends a refused note again. */
    retry: (key: string, id: number, seen: ReadonlySet<string>, give: Give) =>
      list.retry(key, id, seen, voiced(give)),

    /** Forgets a refused note. */
    drop: (key: string, id: number) => list.drop(key, id),
  };
}

export const voiceNotes = createVoiceNotes(openMicrophone, sentList);

export const useTake = (key: string) =>
  useSyncExternalStore(voiceNotes.subscribe, () => voiceNotes.get(key));
