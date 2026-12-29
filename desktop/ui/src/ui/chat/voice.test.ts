import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { VoiceNote } from '../../core/types';
import type { Recorder } from './recorder';
import { createVoiceNotes, LIMIT_SECONDS, type Outcome } from './voice';

const AUDIO = { audioBase64: 'c291bmQ=', mimeType: 'audio/mp4' };
const NOTHING: ReadonlySet<string> = new Set();

function microphone() {
  const recorder = {
    level: vi.fn(() => 0.5),
    stop: vi.fn(async () => AUDIO),
    cancel: vi.fn(),
  } satisfies Recorder;
  const open = vi.fn(async (): Promise<Recorder> => recorder);
  return { recorder, open, notes: createVoiceNotes(open) };
}

const seconds = (n: number) => vi.advanceTimersByTimeAsync(n * 1000);

async function recording(n = 7) {
  const mic = microphone();
  await mic.notes.start('a');
  await seconds(n);
  return mic;
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

describe('a voice note', () => {
  it('counts the time and hears the input while it records', async () => {
    const { notes } = await recording();
    expect(notes.get('a')).toMatchObject({ phase: 'recording', seconds: 7 });
    expect(notes.get('a')!.levels.at(-1)).toBe(0.5);
  });

  it('releases the microphone when he discards it', async () => {
    const { notes, recorder } = await recording();
    notes.discard('a');
    expect(recorder.cancel).toHaveBeenCalledOnce();
    expect(notes.get('a')).toBeUndefined();
  });

  it.each([
    ['NotAllowedError', 'Ortzi cannot use the microphone'],
    ['NotFoundError', 'No microphone found'],
  ])('says in one sentence why there is no microphone (%s)', async (name, sentence) => {
    const { notes, open } = microphone();
    open.mockRejectedValueOnce(Object.assign(new Error('refused'), { name }));
    expect(await notes.start('a')).toBe(sentence);
    expect(notes.get('a')).toBeUndefined();
  });

  it('asks for one microphone however often he presses', async () => {
    const { notes, open } = microphone();
    await Promise.all([notes.start('a'), notes.start('a')]);
    expect(open).toHaveBeenCalledOnce();
  });

  it('gives the composer back at once, and keeps the note until the core answers', async () => {
    const { notes, recorder } = await recording();
    let answer!: (outcome: Outcome) => void;
    const given: VoiceNote[] = [];
    const sent = notes.send('a', NOTHING, (voice) => {
      given.push(voice);
      return new Promise((resolve) => (answer = resolve));
    });
    expect(notes.get('a')).toBeUndefined();
    expect(notes.sent('a')).toMatchObject([{ seconds: 7, reason: null }]);
    await seconds(3);
    expect(given).toEqual([{ ...AUDIO, seconds: 7 }]);
    expect(recorder.stop).toHaveBeenCalledOnce();
    answer({ item: 'i1' });
    await sent;
    expect(notes.sent('a')).toEqual([]);
  });

  it('keeps the note that the core refuses, with the reason, to send again', async () => {
    const { notes, recorder } = await recording();
    const give = vi.fn(async (_voice: VoiceNote): Promise<Outcome> => ({ reason: 'No words' }));
    await notes.send('a', NOTHING, give);
    expect(notes.sent('a')).toMatchObject([{ seconds: 7, reason: 'No words' }]);
    give.mockResolvedValue({ item: null });
    await notes.retry('a', notes.sent('a')[0]!.id, NOTHING, give);
    expect(give.mock.calls[1]).toEqual(give.mock.calls[0]);
    expect(recorder.stop).toHaveBeenCalledOnce();
    expect(notes.sent('a')).toEqual([]);
  });

  it('forgets a refused note that he discards', async () => {
    const { notes } = await recording();
    await notes.send('a', NOTHING, async () => ({ reason: 'No words' }));
    notes.drop('a', notes.sent('a')[0]!.id);
    expect(notes.sent('a')).toEqual([]);
  });

  it('takes a refused note along when its draft moves, and leaves one that is on its way', async () => {
    const { notes } = await recording();
    await notes.send('a', NOTHING, async () => ({ reason: 'No words' }));
    await notes.start('a');
    void notes.send('a', NOTHING, () => new Promise<Outcome>(() => {}));
    notes.move('a', 'b');
    expect(notes.sent('b')).toMatchObject([{ reason: 'No words' }]);
    expect(notes.sent('a')).toMatchObject([{ reason: null }]);
  });

  it('does not let a second note take the row of the first one', async () => {
    const { notes } = await recording();
    let answer!: (outcome: Outcome) => void;
    const first = notes.send('a', NOTHING, () => new Promise((resolve) => (answer = resolve)));
    await notes.start('a');
    await seconds(7);
    void notes.send('a', NOTHING, () => new Promise<Outcome>(() => {}));
    answer({ item: 'i1' });
    await first;
    // The first note's message is not new to the second one.
    expect(notes.sent('a')).toHaveLength(1);
    expect(notes.sent('a')[0]!.seen.has('i1')).toBe(true);
  });

  it('stops by itself at the limit and waits', async () => {
    const { notes, recorder } = await recording(LIMIT_SECONDS + 60);
    expect(recorder.stop).toHaveBeenCalledOnce();
    expect(notes.get('a')).toMatchObject({ phase: 'waiting', seconds: LIMIT_SECONDS });
  });

  it('stops and is kept when its composer leaves the screen', async () => {
    const { notes, recorder } = await recording();
    notes.leave('a');
    await seconds(5);
    expect(recorder.stop).toHaveBeenCalledOnce();
    expect(notes.get('a')).toMatchObject({ phase: 'waiting', seconds: 7 });
  });

  it('releases a microphone that is granted after its composer left', async () => {
    const { notes, recorder } = microphone();
    const started = notes.start('a');
    notes.leave('a');
    await started;
    expect(recorder.cancel).toHaveBeenCalledOnce();
    expect(notes.get('a')).toBeUndefined();
  });

  it('goes on recording when its draft moves to another place', async () => {
    const { notes } = await recording();
    notes.move('a', 'b');
    notes.leave('a');
    await seconds(2);
    expect(notes.get('a')).toBeUndefined();
    expect(notes.get('b')).toMatchObject({ phase: 'recording', seconds: 9 });
  });
});
