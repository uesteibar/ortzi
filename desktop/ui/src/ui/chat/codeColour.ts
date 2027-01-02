// The colour of code in a fenced block: weight and grey, never a hue (docs/design.md, "Replies").
// One rule for every language: words that a language keeps for itself are bold, strings and
// numbers are grey, comments are lighter grey. The text stays the code, so a copy gives it plain.

const KEYWORDS = new Set(
  (
    'as async await break case catch class const continue def default defer del do elif else enum ' +
    'except export extends false final finally fn for from func function go if impl import in ' +
    'interface is let loop match mod module mut new nil none not null or package private protected ' +
    'pub public raise return self static struct super switch then this throw trait true try type ' +
    'typeof undefined unless use val var void when where while with yield and end fun object ' +
    'select insert update delete create table values into set join on group order by limit ' +
    'echo fi esac done local'
  ).split(' '),
);

/** Languages whose comments begin with `#`. Without a language `#` begins one after a space. */
const HASH = new Set(
  'sh bash zsh shell console python py yaml yml toml ruby rb r perl make makefile dockerfile ini conf nix elixir ex'.split(
    ' ',
  ),
);
const DASH = new Set('sql lua haskell hs elm ada'.split(' '));

const escape = (text: string) =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

const span = (kind: 'k' | 's' | 'c', text: string) => `<span class="${kind}">${escape(text)}</span>`;

/** The code as HTML, with its words marked. */
export function codeColour(code: string, language = ''): string {
  const lang = language.toLowerCase();
  const hashes = HASH.has(lang) || lang === '';
  const dashes = DASH.has(lang);
  let out = '';
  let at = 0;
  let lineStart = true;
  while (at < code.length) {
    const rest = code.slice(at);
    const c = code[at]!;
    const before = at === 0 ? '\n' : code[at - 1]!;
    let length = 0;
    let kind: 'k' | 's' | 'c' | null = null;
    if (rest.startsWith('/*')) {
      const end = rest.indexOf('*/', 2);
      length = end < 0 ? rest.length : end + 2;
      kind = 'c';
    } else if (rest.startsWith('<!--')) {
      const end = rest.indexOf('-->', 4);
      length = end < 0 ? rest.length : end + 3;
      kind = 'c';
    } else if (
      (rest.startsWith('//') && !/[:\w]/.test(before)) ||
      (c === '#' && hashes && (HASH.has(lang) ? !/[\w$]/.test(before) : /\s/.test(before))) ||
      (rest.startsWith('--') && dashes)
    ) {
      const end = rest.indexOf('\n');
      length = end < 0 ? rest.length : end;
      kind = 'c';
    } else if (c === '"' || c === "'" || c === '`') {
      const end = closingQuote(rest, c);
      if (end > 0 && !(c === "'" && /\w/.test(before))) {
        length = end + 1;
        kind = 's';
      }
    } else if (/[0-9]/.test(c) && !/[\w.]/.test(before)) {
      length = /^[0-9][0-9_.xXa-fA-F]*/.exec(rest)![0].length;
      kind = 's';
    } else if (/[A-Za-z_]/.test(c) && !/[\w$]/.test(before)) {
      const word = /^[A-Za-z_][\w-]*/.exec(rest)![0].replace(/-+$/, '');
      length = word.length;
      // A key of a configuration file: `retry:` at the start of its line.
      const key = lineStart && /^\s*:(\s|$)/.test(code.slice(at + length));
      if (key || KEYWORDS.has(word)) kind = 'k';
    }
    if (length === 0) length = 1;
    const piece = code.slice(at, at + length);
    out += kind ? span(kind, piece) : escape(piece);
    if (piece.includes('\n')) lineStart = true;
    else if (!/^[\s-]+$/.test(piece)) lineStart = false;
    at += length;
  }
  return out;
}

/** Where a string that begins with `quote` ends on its line. -1: it does not. */
function closingQuote(text: string, quote: string): number {
  for (let at = 1; at < text.length; at++) {
    const c = text[at];
    if (c === '\\') at++;
    else if (c === quote) return at;
    else if (c === '\n' && quote !== '`') return -1;
  }
  return -1;
}
