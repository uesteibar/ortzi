import { describe, expect, it, vi } from 'vitest';
import { createAttached, type Fit, LIMIT_BYTES, pasted } from './attached';

const file = (name: string, type = 'text/plain', size = 3) =>
  ({ name, type, size }) as unknown as File;

/** Takes them all: the limits of a message are the core's. */
const all: Fit = async (_, added) => ({ taken: added.map(() => true), refusal: null });

const names = (attached: ReturnType<typeof createAttached>, key: string) =>
  attached.list(key).map((f) => f.name);

describe('attached files', () => {
  it('are kept for their composer, and have their content once it is read', async () => {
    const attached = createAttached(async (picked) => `content of ${picked.name}`);
    attached.add('a', [file('one.txt'), file('two.bin', '')], all);
    expect(names(attached, 'a')).toEqual(['one.txt', 'two.bin']);
    expect(attached.list('b')).toEqual([]);
    await vi.waitFor(() =>
      expect(attached.list('a').map((f) => f.base64)).toEqual([
        'content of one.txt',
        'content of two.bin',
      ]),
    );
    expect(attached.list('a')[1]!.mimeType).toBe('application/octet-stream');
  });

  it('take no file over the limit, do not read it, and say which', async () => {
    const read = vi.fn(async () => '');
    const attached = createAttached(read);
    const fits = file('fits.zip', 'application/zip', LIMIT_BYTES);
    attached.add('a', [file('film.mov', 'video/quicktime', LIMIT_BYTES + 1), fits], all);
    expect(names(attached, 'a')).toEqual(['fits.zip']);
    await vi.waitFor(() => expect(read.mock.calls).toEqual([[fits]]));
    expect(attached.note('a')).toBe('film.mov is larger than 64 MB');
    attached.add('a', [file('next.txt')], all);
    expect(attached.note('a')).toBeUndefined();
  });

  it('let go of what does not fit a message, say why, and judge one choice after the other', async () => {
    const read = vi.fn(async () => 'eA==');
    const attached = createAttached(read);
    const two: Fit = async (held, added) => {
      const taken = added.map((_, i) => held.length + i < 2);
      return { taken, refusal: taken.every(Boolean) ? null : 'A message takes at most 2 files' };
    };
    attached.add('a', [file('one.txt')], two);
    attached.add('a', [file('two.txt'), file('three.txt')], two);

    await vi.waitFor(() => expect(names(attached, 'a')).toEqual(['one.txt', 'two.txt']));
    expect(attached.note('a')).toBe('A message takes at most 2 files');
    await vi.waitFor(() => expect(read).toHaveBeenCalledTimes(2));
  });

  it('let a file go that can not be read, and say so', async () => {
    const attached = createAttached(async () => Promise.reject(new Error('gone')));
    attached.add('a', [file('folder')], all);
    await vi.waitFor(() => expect(attached.note('a')).toBe('folder could not be read'));
    expect(attached.list('a')).toEqual([]);
  });

  it('go along with their draft, and are read also after they moved', async () => {
    let answer!: (content: string) => void;
    const attached = createAttached(() => new Promise((resolve) => (answer = resolve)));
    attached.add('a', [file('one.txt')], all);
    attached.move('a', 'b');
    await vi.waitFor(() => expect(answer).toBeDefined());
    answer('b25l');
    await vi.waitFor(() => expect(attached.list('b')[0]?.base64).toBe('b25l'));
    expect(attached.list('a')).toEqual([]);
  });
});

describe('a paste', () => {
  const now = new Date(2026, 0, 2, 9, 5, 7);
  const taken = (files: File[], text: string) => pasted(files, text, now).map((f) => f.name);
  const picture = () => new File(['x'], 'image.png', { type: 'image/png' });
  const report = () => new File(['x'], 'report.pdf', { type: 'application/pdf' });

  it.each([
    ['a picture gets a name with the time', [picture()], '', ['Pasted image 09.05.07.png']],
    ['a copied file keeps its name, also with its name as text', [report()], 'report.pdf', [
      'report.pdf',
    ]],
    ['text that comes with a picture of itself stays text', [picture()], 'Total 12', []],
    ['text alone stays text', [], 'hello', []],
  ])('%s', (_, files, text, expected) => {
    expect(taken(files, text)).toEqual(expected);
  });
});
