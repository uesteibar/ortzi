import { describe, expect, it } from 'vitest';
import { initialState, reduce, type Action, type State } from './state';

const after = (...actions: Action[]): State => actions.reduce(reduce, initialState('http://a:1'));
const typed: Action[] = [
  { type: 'edit', field: 'username', value: 'ada' },
  { type: 'edit', field: 'password', value: 'secret' },
  { type: 'edit', field: 'token', value: 'abc' },
];

describe('the Connect state', () => {
  it('asks for a username and a password first', () => {
    expect(after()).toMatchObject({ method: 'password', address: 'http://a:1' });
  });

  it('swaps to the session token and back, with what was typed and no old error', () => {
    const refused: Action[] = [
      ...typed,
      { type: 'start', what: 'connect' },
      { type: 'failed', message: 'No' },
    ];
    expect(after(...refused, { type: 'swap' })).toMatchObject({ method: 'token', error: null });
    expect(after(...refused, { type: 'swap' }, { type: 'swap' })).toMatchObject({
      method: 'password',
      username: 'ada',
      token: 'abc',
    });
  });

  it('empties only the password after a failed sign-in', () => {
    const state = after(
      ...typed,
      { type: 'start', what: 'connect' },
      { type: 'failed', message: 'No' },
    );
    expect(state).toMatchObject({
      address: 'http://a:1',
      username: 'ada',
      password: '',
      busy: null,
      error: 'No',
    });
  });

  it.each<[string, Action[]]>([
    ['a failed token', [{ type: 'swap' }, { type: 'start', what: 'connect' }]],
    ['a failed demo', [{ type: 'start', what: 'demo' }]],
  ])('keeps every field after %s', (_name, attempt) => {
    const state = after(...typed, ...attempt, { type: 'failed', message: 'No' });
    expect(state).toMatchObject({ password: 'secret', token: 'abc' });
  });
});
