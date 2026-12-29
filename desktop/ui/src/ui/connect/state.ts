// What Connect holds: the fields, how to sign in, and what it is doing.

export type Method = 'password' | 'token';
export type Field = 'address' | 'username' | 'password' | 'token';

export interface State {
  method: Method;
  address: string;
  username: string;
  password: string;
  token: string;
  busy: 'connect' | 'demo' | null;
  error: string | null;
}

export type Action =
  | { type: 'edit'; field: Field; value: string }
  | { type: 'swap' }
  | { type: 'start'; what: 'connect' | 'demo' }
  | { type: 'failed'; message: string };

export function initialState(address: string): State {
  return {
    method: 'password',
    address,
    username: '',
    password: '',
    token: '',
    busy: null,
    error: null,
  };
}

export function reduce(state: State, action: Action): State {
  switch (action.type) {
    case 'edit':
      return { ...state, [action.field]: action.value };
    case 'swap':
      return { ...state, method: state.method === 'password' ? 'token' : 'password', error: null };
    case 'start':
      return { ...state, busy: action.what, error: null };
    case 'failed': {
      // A password is typed again after any sign-in that failed.
      const signIn = state.busy === 'connect' && state.method === 'password';
      return {
        ...state,
        password: signIn ? '' : state.password,
        busy: null,
        error: action.message,
      };
    }
  }
}
