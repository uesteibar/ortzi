// The marks of the find, over what is drawn: the text of the page stays as it is. The core says
// where the words are in a text, by the rule that counts the messages.
import type { CoreStore } from '../../core/store';
import type { TextRange } from '../../core/types';

/** What a message shows, without its time and without the length of a voice note. The name of a
 * bot's file is a part of what the bot says. */
const TEXTS = '.bubble, .body, .parts .bf-n';
const NO_TEXT = '.vnote';
const BLOCKS = 'p, li, pre, td, th, h1, h2, h3, h4, h5, h6, blockquote, div';
/** The names under which the style sheet knows the marks. */
const ALL = 'find';
const NOW = 'find-now';

/** The text of an element, a line for each block of it, and where each piece of it stands. */
interface Drawn {
  text: string;
  pieces: { node: Text; from: number }[];
}

function read(element: Element): Drawn {
  const pieces: Drawn['pieces'] = [];
  let text = '';
  let block: Element | null = null;
  const walk = document.createTreeWalker(element, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
  for (let node = walk.nextNode(); node; node = walk.nextNode()) {
    if (node.nodeName === 'BR') text += '\n';
    if (!(node instanceof Text) || node.parentElement!.closest(NO_TEXT)) continue;
    const own = node.parentElement!.closest(BLOCKS);
    if (own !== block) text += '\n';
    block = own;
    pieces.push({ node, from: text.length });
    text += node.data;
  }
  return { text, pieces };
}

function rangeOf({ pieces }: Drawn, { from, to }: TextRange): Range | null {
  const holding = (at: number) => pieces.findLast((piece) => piece.from <= at);
  const [first, last] = [holding(from), holding(to - 1)];
  if (!first || !last) return null;
  const range = document.createRange();
  range.setStart(first.node, Math.min(from - first.from, first.node.length));
  range.setEnd(last.node, Math.min(to - last.from, last.node.length));
  return range;
}

/** What the core said of a text. A reply that streams keeps the marks of what it had. */
interface Known {
  words: string;
  text: string;
  ranges: TextRange[];
}

/** The marks in the rows of one list. `changed` is called when the core has said more of them. */
export function createMarks(store: CoreStore, changed: () => void) {
  const known = new WeakMap<Element, Known>();
  let asking = false;

  const inside = (row: Element) => [...row.querySelectorAll(TEXTS)];

  /** Asks for the texts whose marks are not known, all in one. */
  async function ask(words: string, missing: Map<Element, string>) {
    if (asking) return;
    asking = true;
    const texts = [...missing.values()];
    const answer = await store.attempt<TextRange[][]>({
      method: 'findMarks',
      params: { texts, text: words },
    });
    asking = false;
    if ('result' in answer) {
      [...missing.keys()].forEach((element, i) =>
        known.set(element, { words, text: texts[i]!, ranges: answer.result[i]! }),
      );
      changed();
    }
  }

  return {
    /**
     * Marks the words in all of `rows`, those of `now` strongly. Gives the first mark of `now`:
     * `undefined` while it is not known.
     */
    paint(rows: Iterable<Element>, words: string, now: Element | null): Range | null | undefined {
      const all: Range[] = [];
      const here: Range[] = [];
      const missing = new Map<Element, string>();
      let waits = false;
      for (const row of rows) {
        for (const element of inside(row)) {
          const drawn = read(element);
          const held = known.get(element);
          const holds = held?.words === words && drawn.text.startsWith(held.text);
          if (!holds || held.text !== drawn.text) {
            missing.set(element, drawn.text);
            waits ||= row === now && !holds;
          }
          if (!holds) continue;
          for (const at of held.ranges) {
            const range = rangeOf(drawn, at);
            if (range) (row === now ? here : all).push(range);
          }
        }
      }
      if (missing.size) void ask(words, missing);
      // A WebKit from before Safari 17.2 has none: there the view still goes to the message.
      if (typeof Highlight !== 'undefined') {
        CSS.highlights.set(ALL, new Highlight(...all));
        CSS.highlights.set(NOW, new Highlight(...here));
      }
      return waits ? undefined : (here[0] ?? null);
    },
    clear() {
      if (typeof Highlight === 'undefined') return;
      CSS.highlights.delete(ALL);
      CSS.highlights.delete(NOW);
    },
  };
}
