import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { VoiceNote } from '../../core/types';
import type { Recorder } from './recorder';
import { createVoiceNotes, LIMIT_SECONDS } from './voice';

const AUDIO = { audioBase64: 'c291bmQ=', mimeType: 'audio/mp4' };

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

  it('hands over what it heard, and waits while the core works', async () => {
    const { notes, recorder } = await recording();
    let answer!: (taken: boolean) => void;
    const given: VoiceNote[] = [];
    const sent = notes.send('a', (voice) => {
      given.push(voice);
      return new Promise((resolve) => (answer = resolve));
    });
    await seconds(3);
    expect(given).toEqual([{ ...AUDIO, seconds: 7 }]);
    expect(recorder.stop).toHaveBeenCalledOnce();
    expect(notes.get('a')).toMatchObject({ phase: 'sending', seconds: 7 });
    answer(true);
    await sent;
    expect(notes.get('a')).toBeUndefined();
  });

  it('keeps the recording that the core refuses, to send again', async () => {
    const { notes, recorder } = await recording();
    const give = vi.fn(async (_voice: VoiceNote) => false);
    await notes.send('a', give);
    expect(notes.get('a')).toMatchObject({ phase: 'waiting', seconds: 7 });
    give.mockResolvedValue(true);
    await notes.send('a', give);
    expect(give.mock.calls[1]).toEqual(give.mock.calls[0]);
    expect(recorder.stop).toHaveBeenCalledOnce();
    expect(notes.get('a')).toBeUndefined();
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
