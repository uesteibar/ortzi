import { describe, expect, it } from 'vitest';
import type { Item } from '../../core/types';
import { newReplies } from './news';

const reply = (id: string, markdown: string, streaming = false) =>
  ({ id, timeMs: 0, body: { type: 'reply', markdown, streaming, to: null } }) as Item;

const asked = (id: string) =>
  ({
    id,
    timeMs: 0,
    body: { type: 'user', text: 'x', steer: false, voiceSeconds: null, files: [], notSent: null },
  }) as Item;

const ids = (was: Item[], now: Item[]) => newReplies(was, now).map((item) => item.id);

describe('the replies that are new and whole', () => {
  it('says a reply when it is no longer growing, not before', () => {
    const growing = [asked('u'), reply('r', 'Half', true)];
    expect(ids([asked('u')], growing)).toEqual([]);
    expect(ids(growing, [asked('u'), reply('r', 'Half and', true)])).toEqual([]);
    const whole = [asked('u'), reply('r', 'Half and half')];
    expect(ids(growing, whole)).toEqual(['r']);
    expect(ids(whole, whole)).toEqual([]);
  });

  it('says one that arrives whole at the end', () => {
    expect(ids([asked('u')], [asked('u'), reply('r', 'Done')])).toEqual(['r']);
  });

  it('says one that a steer cuts, and then the one that follows it', () => {
    const growing = [asked('u'), reply('r', 'First', true)];
    const cut = [asked('u'), reply('r', 'First'), asked('s'), reply('r2', 'Then', true)];
    expect(ids(growing, cut)).toEqual(['r']);
    expect(ids(cut, [...cut.slice(0, 3), reply('r2', 'Then this')])).toEqual(['r2']);
  });

  it('says nothing of older rows that come above', () => {
    const shown = [asked('u'), reply('r', 'Newest')];
    expect(ids(shown, [asked('o'), reply('old', 'Older'), ...shown])).toEqual([]);
  });

  it('says one that comes above what he sent and still waits below', () => {
    const shown = [asked('u'), reply('r', 'One'), asked('later')];
    expect(ids(shown, [...shown.slice(0, 2), reply('r2', 'Two'), shown[2]!])).toEqual(['r2']);
  });

  it('says nothing of the history of a chat that had nothing', () => {
    expect(ids([], [asked('u'), reply('r', 'From before')])).toEqual([]);
  });

  it('does not say a reply again when it only gets another id', () => {
    expect(ids([asked('u'), reply('r', 'Done')], [asked('row'), reply('row-r', 'Done')])).toEqual([]);
  });

  it('says a second reply with the same words', () => {
    const first = [asked('u'), reply('r', 'Done')];
    expect(ids(first, [...first, asked('u2'), reply('r2', 'Done')])).toEqual(['r2']);
  });
});
