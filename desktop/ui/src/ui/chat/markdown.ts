// A bot's reply is markdown from outside the app: it is parsed, then cleaned, before it is drawn.
import DOMPurify from 'dompurify';
import { marked, Renderer, type Tokens } from 'marked';

/** A reply links to web pages only. Any other address is dropped, and its words stay. */
const WEB_PAGE = /^https?:\/\//i;

let purify: typeof DOMPurify | undefined;

function cleaner() {
  if (!purify) {
    purify = DOMPurify(window);
    purify.addHook('afterSanitizeAttributes', (node) => {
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

/** A column of text gets a least width, so that it does not stand one word to a line. */
const textWidth = (letters: number) => (letters > 40 ? 'wider' : letters > 18 ? 'wide' : undefined);

marked.use({
  renderer: {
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

const parsed = new WeakMap<{ markdown: string }, string>();

/** A reply is parsed once for as long as it stands: another text comes as another body. */
export function replyHtml(body: { markdown: string }): string {
  let html = parsed.get(body);
  if (html === undefined) parsed.set(body, (html = renderMarkdown(body.markdown)));
  return html;
}

export function renderMarkdown(markdown: string): string {
  return cleaner().sanitize(marked.parse(markdown, { async: false }), {
    FORBID_TAGS: ['form', 'input', 'style'],
    // A drawing's own kind of link would pass by the rule above.
    FORBID_ATTR: ['style', 'xlink:href'],
  });
}
