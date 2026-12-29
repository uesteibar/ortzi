import { describe, expect, it } from 'vitest';
import { elapsed, since, when } from './format';

// A Tuesday at 23:38 local time.
const now = new Date(2026, 11, 29, 23, 38).getTime();
const min = 60_000;
const at = (month: number, day: number, hour = 12) => new Date(2026, month, day, hour).getTime();

describe('when a row last moved', () => {
  it.each([
    [now - 20_000, 'now'],
    [now - 12 * min, '12 min'],
    [now - 125 * min, '2 h'],
    [at(11, 29, 1), '22 h'],
    [at(11, 28, 23), 'Yesterday'],
    [at(11, 26), 'Sat'],
    [at(11, 23), 'Wed'],
    [at(11, 22), '22 Dec'],
  ])('shows %d as %s', (time, label) => {
    expect(when(time, now)).toBe(label);
  });
});

it('says how long a request has waited', () => {
  expect(since(now - 30_000, now)).toBe('1 min');
  expect(since(now - 4 * min, now)).toBe('4 min');
  expect(since(now - 130 * min, now)).toBe('2 h');
});

it('counts a running turn in seconds', () => {
  expect(elapsed(now - 45_000, now)).toBe('45s');
  expect(elapsed(now - 662_000, now)).toBe('11m 02s');
});
