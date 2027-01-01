import { describe, expect, it } from 'vitest';
import { createPictureCache } from './pictureCache';

const URL = 'data:image/png;base64,AAAAAAAAAAAA';
const settle = () => new Promise((done) => setTimeout(done));

/** A core that answers each read with `URL`, or fails while `broken`. */
function core(limit?: number) {
  const reads: string[] = [];
  const link = { broken: false };
  const cache = createPictureCache(async (id) => {
    reads.push(id);
    if (link.broken) throw new Error('away');
    return URL;
  }, limit);
  return { cache, reads, link };
}

describe('the picture cache', () => {
  it('reads a picture once, for every place that shows it and after it is shown again', async () => {
    const { cache, reads } = core();
    const release = [cache.hold('a'), cache.hold('a')];
    await settle();
    expect(cache.get('a')).toBe(URL);

    for (const one of release) one();
    cache.hold('a');
    await settle();
    expect(reads).toEqual(['a']);
  });

  it('asks again for a read that failed, when asked to', async () => {
    const { cache, reads, link } = core();
    link.broken = true;
    cache.hold('a');
    await settle();
    expect(cache.get('a')).toBeUndefined();

    link.broken = false;
    cache.again();
    await settle();
    expect(cache.get('a')).toBe(URL);
    expect(reads).toEqual(['a', 'a']);
  });

  it('does not ask again for what nothing shows any more', async () => {
    const { cache, reads, link } = core();
    link.broken = true;
    cache.hold('a')();
    await settle();

    cache.again();
    expect(reads).toEqual(['a']);
  });

  it('drops the oldest that nothing shows when it is over its limit', async () => {
    const { cache } = core(URL.length * 2);
    cache.hold('shown');
    await settle();
    cache.hold('old')();
    await settle();
    cache.hold('new')();
    await settle();

    expect(cache.get('old')).toBeUndefined();
    expect(cache.get('shown')).toBe(URL);
    expect(cache.get('new')).toBe(URL);
  });

  it('keeps all that is shown, over its limit', async () => {
    const { cache } = core(1);
    cache.hold('a');
    cache.hold('b');
    await settle();

    expect([cache.get('a'), cache.get('b')]).toEqual([URL, URL]);
  });
});
