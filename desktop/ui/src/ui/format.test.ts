import { afterEach, describe, expect, it, vi } from 'vitest';
import { dayName, elapsed, resets, sameDay, since, when } from './format';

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

describe('when a limit resets', () => {
  it.each([
    [now + 5 * min, '23:43'],
    [now + 30 * min, 'Wed 00:08'],
    [new Date(2027, 0, 4, 4).getTime(), 'Mon 04:00'],
    // The weekday of today would read as today.
    [new Date(2027, 0, 5, 9).getTime(), '5 Jan'],
  ])('shows %d as %s', (time, label) => {
    expect(resets(time, now)).toBe(label);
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

describe('what a day of the chat is called', () => {
  it.each([
    [at(11, 29, 0), 'Today'],
    [at(11, 28, 23), 'Yesterday'],
    [at(11, 27), 'Sunday'],
    [at(11, 23), 'Wednesday'],
    [at(11, 22), '22 December'],
    [new Date(2025, 11, 29).getTime(), '29 December 2025'],
  ])('calls %d %s', (time, name) => {
    expect(dayName(time, now)).toBe(name);
  });

  it('calls a time ahead of the clock today', () => {
    expect(dayName(now + 60 * min, now)).toBe('Today');
  });
});

// The clocks of Europe go forward on 29 March 2026 and back on 25 October.
describe('days across a change of the clocks', () => {
  afterEach(() => vi.unstubAllEnvs());

  type Wall = [year: number, month: number, day: number, hour: number, minute: number];

  it.each<[string, Wall, Wall]>([
    ['a day of 23 hours', [2026, 2, 29, 0, 30], [2026, 2, 30, 0, 30]],
    ['a day of 25 hours', [2026, 9, 24, 23, 30], [2026, 9, 25, 23, 30]],
  ])('counts %s as one', (_, then, seen) => {
    vi.stubEnv('TZ', 'Europe/Madrid');
    const time = new Date(...then).getTime();
    const at = new Date(...seen).getTime();

    expect(dayName(time, at)).toBe('Yesterday');
    expect(sameDay(time, at)).toBe(false);
  });

  it('goes by the calendar and not by 24 hours', () => {
    expect(sameDay(at(11, 28, 23), at(11, 29, 0))).toBe(false);
    expect(sameDay(at(11, 29, 0), at(11, 29, 23))).toBe(true);
  });
});
