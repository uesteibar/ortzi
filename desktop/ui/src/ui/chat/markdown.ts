// A bot's reply is markdown from outside the app: it is parsed, then cleaned, before it is drawn.
import DOMPurify from 'dompurify';
import { marked, Renderer, type Tokens } from 'marked';
import temml from 'temml';
import 'temml/dist/Temml-Local.css';
import { codeColour } from './codeColour';

/** A reply links to web pages only. Any other address is dropped, and its words stay. */
const WEB_PAGE = /^https?:\/\//i;
const LINKS = new Set(['A', 'AREA']);
/** What a reply draws is in the reply: for a picture of the web the core has a part. */
const DRAWN_FROM = ['src', 'srcset', 'poster', 'background', 'href'];
const INSIDE = /^data:/i;

let purify: typeof DOMPurify | undefined;

function cleaner() {
  if (!purify) {
    purify = DOMPurify(window);
    purify.addHook('afterSanitizeAttributes', (node) => {
      if (!LINKS.has(node.nodeName.toUpperCase())) {
        for (const name of DRAWN_FROM) {
          const address = node.getAttribute(name);
          if (address !== null && !INSIDE.test(address)) node.removeAttribute(name);
        }
        return;
      }
      const address = node.getAttribute('href');
      if (address === null) return;
      if (!WEB_PAGE.test(address)) {
        node.removeAttribute('href');
        return;
      }
      node.setAttribute('target', '_blank');
      node.setAttribute('rel', 'noopener noreferrer');
    });
  }
  return purify;
}

/** Marks the buttons that the app made: a button that a reply writes itself copies nothing. */
export const COPY_MARK = Math.random().toString(36).slice(2);

const icon = (name: string, paths: string) =>
  `<svg class="${name}" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" ` +
  `stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths}</svg>`;
// Lucide `copy` and `check`. Both are there, and the style shows one.
const COPY_BUTTON =
  `<button type="button" class="codecopy" data-copy="${COPY_MARK}" aria-label="Copy code">` +
  icon(
    'copy-icon',
    '<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/>' +
      '<path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  ) +
  icon('done-icon', '<path d="M20 6 9 17l-5-5"/>') +
  '</button>';

/** What a formula in a line begins with, inside its code: the core writes it (core/src/math.rs). */
const FORMULA = '\uE000';
/** A formula on lines of its own is a fenced block of this language. */
const FORMULAS = 'math';
const CALLOUT = /^\s*\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\][ \t]*\n?/i;

const escapeHtml = (text: string) =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** A formula as MathML. One that does not parse stays as the bot wrote it. */
function formula(tex: string, display: boolean): string {
  try {
    const drawn = temml.renderToString(tex, { displayMode: display, throwOnError: true });
    return display ? `<div class="formula">${drawn}</div>\n` : `<span class="formula">${drawn}</span>`;
  } catch {
    const written = display ? `$$${tex}$$` : `$${tex}$`;
    return display ? `<p>${escapeHtml(written)}</p>\n` : escapeHtml(written);
  }
}

// Lucide `check`, in the box of a ticked task.
const TICK = icon('tick-icon', '<path d="M20 6 9 17l-5-5"/>');

/** Long text gets a least width, so that it does not stand one word to a line. Short text stays on one. */
const textWidth = (letters: number) => (letters > 40 ? 'wider' : letters > 18 ? 'wide' : 'short');

marked.use({
  renderer: {
    code(token: Tokens.Code) {
      const language = (token.lang ?? '').trim().split(/\s/)[0] ?? '';
      if (language === FORMULAS) return formula(token.text, true);
      const code = token.text.replace(/\n$/, '') + '\n';
      const kind = language ? ` class="language-${escapeHtml(language)}"` : '';
      const pre = `<pre><code${kind}>${codeColour(code, language)}</code></pre>\n`;
      return `<div class="code">${pre}${COPY_BUTTON}</div>\n`;
    },
    codespan(token: Tokens.Codespan) {
      const ticks = /^`+/.exec(token.raw)![0].length;
      const inside = token.raw.slice(ticks, -ticks);
      if (!inside.startsWith(FORMULA)) return false;
      return formula(inside.slice(FORMULA.length).trimEnd(), false);
    },
    // Read only: a box, ticked or not, that a screen reader says.
    checkbox({ checked }: Tokens.Checkbox) {
      const said = checked ? 'Done' : 'Not done';
      return `<span class="task${checked ? ' done' : ''}" role="img" aria-label="${said}">${checked ? TICK : ''}</span>`;
    },
    // `> [!WARNING]`: a bar and the word.
    blockquote(token: Tokens.Blockquote) {
      const kind = CALLOUT.exec(token.text);
      if (!kind) return false;
      const word = kind[1]!.charAt(0).toUpperCase() + kind[1]!.slice(1).toLowerCase();
      const inner = this.parser.parse(marked.lexer(token.text.slice(kind[0].length)));
      return `<div class="callout"><b>${word}</b>${inner}</div>\n`;
    },
    // Without its address it says what it is of.
    image(token: Tokens.Image) {
      const drawn = Renderer.prototype.image.call(this, token);
      if (INSIDE.test(token.href)) return drawn;
      return this.parser.parseInline(token.tokens, this.parser.textRenderer);
    },
    // A table that does not fit scrolls inside its own box, not the message.
    table(token: Tokens.Table) {
      return `<div class="tablex">${Renderer.prototype.table.call(this, token)}</div>`;
    },
    tablecell({ tokens, header, align }: Tokens.TableCell) {
      const tag = header ? 'th' : 'td';
      const side = align ? ` align="${align}"` : '';
      let content = this.parser.parseInline(tokens);
      const width = header ? undefined : textWidth(content.replace(/<[^>]*>/g, '').length);
      // The least width stands on a box inside the cell: WebKit does not hold it on the cell.
      if (width) content = `<div class="${width}">${content}</div>`;
      return `<${tag}${side}>${content}</${tag}>\n`;
    },
  },
});

/** A reply, or the words between two files of one. */
export type Words = { markdown: string } | { text: string };

const parsed = new WeakMap<Words, string>();

/** A reply is parsed once for as long as it stands: another text comes as another body. */
export function replyHtml(body: Words): string {
  let html = parsed.get(body);
  if (html === undefined) {
    html = renderMarkdown('markdown' in body ? body.markdown : body.text);
    parsed.set(body, html);
  }
  return html;
}

/** Where a reply that shows at its pace may end, at `at` or before: not inside a formula, which
 *  would show as code by halves. */
export function shownEnd(markdown: string, at: number): number {
  if (!markdown.includes(FORMULA) && !markdown.includes('```' + FORMULAS)) return at;
  const formulas = /(`+)\uE000[\s\S]*?\1|(^|\n)[ \t]*(`{3,})math\n[\s\S]*?\n[ \t]*\3/g;
  for (const found of markdown.matchAll(formulas)) {
    const start = found.index + (found[2]?.length ?? 0);
    if (start >= at) break;
    if (at < found.index + found[0].length) return start;
  }
  return at;
}

export function renderMarkdown(markdown: string): string {
  return cleaner().sanitize(marked.parse(markdown, { async: false }), {
    FORBID_TAGS: ['form', 'input', 'style'],
    // A drawing's own kind of link would pass by the rule above.
    FORBID_ATTR: ['style', 'xlink:href'],
  });
}
