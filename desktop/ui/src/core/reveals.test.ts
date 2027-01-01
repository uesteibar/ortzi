import { describe, expect, it } from 'vitest';
import { createReveals } from './reveals';
import type { Item, Part } from './types';

const reply = (markdown: string, streaming = true, parts: Part[] = []): Item => ({
  id: 'r',
  timeMs: 1,
  body: { type: 'reply', markdown, streaming, to: null, parts },
});

const words = (letters: number) => 'reply '.repeat(Math.ceil(letters / 6)).slice(0, letters);

function clock() {
  let ms = 1000;
  const reveals = createReveals(() => ms);
  return {
    reveals,
    after(by: number) {
      ms += by;
    },
    /** What is on screen now: the shown letters, and how many of them are on the soft edge. */
    see(item: Item, still = false) {
      const { body } = item;
      if (body.type !== 'reply') throw new Error('no reply');
      const reveal = reveals.at(item, still);
      return reveal
        ? { shown: reveal.shown, edge: reveal.shown - reveal.solid }
        : { shown: body.markdown.length, edge: 0 };
    },
  };
}

describe('a reply that comes in one burst', () => {
  it('shows at a steady pace and ends within 2 s, with its edge 240 ms later', () => {
    const { reveals, after, see } = clock();
    const item = reply(words(3000));
    reveals.heard(item);

    after(500);
    expect(see(item).shown).toBeGreaterThanOrEqual(750);
    expect(see(item).shown).toBeLessThan(760);
    after(500);
    expect(see(item).shown).toBeGreaterThanOrEqual(1500);
    expect(see(item).shown).toBeLessThan(1510);
    after(999);
    expect(see(item).shown).toBeGreaterThan(2990);
    after(1);
    expect(see(item).shown).toBe(3000);
    expect(see(item).edge).toBeGreaterThan(0);
    after(239);
    expect(see(item).edge).toBeGreaterThan(0);
    after(1);
    expect(see(item)).toEqual({ shown: 3000, edge: 0 });
  });

  it('goes no slower than 240 characters a second', () => {
    const { reveals, after, see } = clock();
    const item = reply(words(120));
    reveals.heard(item);

    after(499);
    expect(see(item).shown).toBeGreaterThanOrEqual(119);
    after(1);
    expect(see(item).shown).toBe(120);
  });

  it('has an edge of what showed in the last 240 ms', () => {
    const { reveals, after, see } = clock();
    const item = reply(words(2400));
    reveals.heard(item);

    after(1000);
    // 1200 characters a second.
    expect(see(item).edge).toBeGreaterThanOrEqual(288);
    expect(see(item).edge).toBeLessThan(295);
  });

  it('never shows half a word', () => {
    const { reveals, after, see } = clock();
    const text = 'Unquestionably extraordinary\nconsiderations, notwithstanding circumstantial evidence.';
    const item = reply(text);
    reveals.heard(item);

    for (let ms = 0; ms < 700; ms += 7) {
      const { shown } = see(item);
      expect(text.slice(shown)).toMatch(/^(\s|$)/);
      after(7);
    }
    expect(see(item).shown).toBe(text.length);
  });

  it('goes on at its pace when the turn ends', () => {
    const { reveals, after, see } = clock();
    reveals.heard(reply(words(3000)));
    const done = reply(words(3000), false);
    reveals.heard(done);

    after(1000);
    expect(see(done).shown).toBeLessThan(1600);
    after(1240);
    expect(see(done)).toEqual({ shown: 3000, edge: 0 });
  });

  it('takes a new pace from where it is when more text comes', () => {
    const { reveals, after, see } = clock();
    reveals.heard(reply(words(2400)));
    after(1000);
    const longer = reply(words(5200));
    reveals.heard(longer);

    expect(see(longer).shown).toBeLessThan(1210);
    after(1000);
    expect(see(longer).shown).toBeGreaterThanOrEqual(3200);
    expect(see(longer).shown).toBeLessThan(3210);
    after(1000);
    expect(see(longer).shown).toBe(5200);
  });
});

describe('a reply that streams slower than the pace', () => {
  it('is not held back', () => {
    const { reveals, after, see } = clock();
    // 160 characters a second.
    for (let end = 8; end <= 480; end += 8) {
      const item = reply(words(end));
      reveals.heard(item);
      after(49);
      expect(see(item).shown).toBe(end);
      after(1);
    }
  });
});

describe('what shows at once', () => {
  it('is a reply that does not stream when it first shows', () => {
    const { reveals, see } = clock();
    const item = reply(words(3000), false);
    reveals.heard(item);

    expect(see(item)).toEqual({ shown: 3000, edge: 0 });
  });

  it('is every reply with reduced motion', () => {
    const { reveals, see } = clock();
    const item = reply(words(3000));
    reveals.heard(item);

    expect(see(item, true)).toEqual({ shown: 3000, edge: 0 });
  });

  it('is what was revealed before the conversation was left', () => {
    const { reveals, see } = clock();
    reveals.heard(reply(words(3000)));
    reveals.clear();
    const done = reply(words(3000), false);
    reveals.heard(done);

    expect(see(done)).toEqual({ shown: 3000, edge: 0 });
  });
});

describe('a reply with pictures and files', () => {
  it('runs over its words alone', () => {
    const { reveals, after } = clock();
    const parts: Part[] = [
      { type: 'markdown', text: words(1200) },
      { type: 'unloaded', id: 'f', label: 'a.png', reason: null, loads: false },
      { type: 'markdown', text: words(1198) },
    ];
    const item = reply(`${words(1200)}\n\n${words(1198)}`, true, parts);
    reveals.heard(item);

    after(2000);
    expect(reveals.at(item, false)?.shown).toBe(2400);
  });
});
