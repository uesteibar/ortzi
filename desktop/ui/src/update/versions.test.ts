import { describe, expect, it } from 'vitest';
import { isNewer, releasesBetween, type Release } from './versions';

const release = (version: string): Release => ({ version, date: '2026-01-01', changes: [] });
const versions = (releases: Release[]) => releases.map((r) => r.version);

describe('isNewer', () => {
  it.each([
    ['1.2.4', '1.2.3', true],
    ['1.3.0', '1.2.9', true],
    ['2.0.0', '1.99.99', true],
    // By number, not by letter.
    ['1.10.0', '1.9.0', true],
    ['1.2.3', '1.2.3', false],
    ['1.2.2', '1.2.3', false],
    ['0.9.0', '1.0.0', false],
  ])('%s than %s: %s', (version, mine, newer) => {
    expect(isNewer(version, mine)).toBe(newer);
  });

  it('is false for what is not a version', () => {
    expect(isNewer('next', '1.0.0')).toBe(false);
    expect(isNewer('1.0', '0.9.0')).toBe(false);
  });
});

describe('releasesBetween', () => {
  const all = ['1.3.0', '1.2.0', '1.1.0', '1.0.0'].map(release);

  it('gives every release after mine up to the new one, newest first', () => {
    expect(versions(releasesBetween(all, '1.0.0', '1.2.0'))).toEqual(['1.2.0', '1.1.0']);
  });

  it('puts a list in another order right', () => {
    const mixed = [release('1.1.0'), release('1.3.0'), release('1.2.0')];
    expect(versions(releasesBetween(mixed, '1.0.0', '1.3.0'))).toEqual(['1.3.0', '1.2.0', '1.1.0']);
  });

  it('gives nothing when there is nothing newer', () => {
    expect(releasesBetween(all, '1.3.0', '1.3.0')).toEqual([]);
  });

  it('leaves out what a release file holds beside its releases', () => {
    const odd = [null, { version: '1.1.0' }, release('1.2.0')] as unknown as Release[];
    expect(versions(releasesBetween(odd, '1.0.0', '1.2.0'))).toEqual(['1.2.0']);
    expect(releasesBetween(undefined as unknown as Release[], '1.0.0', '1.2.0')).toEqual([]);
  });
});
