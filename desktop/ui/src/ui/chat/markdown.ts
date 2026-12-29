// A bot's reply is markdown from outside the app: it is parsed, then cleaned, before it is drawn.
import DOMPurify from 'dompurify';
import { marked } from 'marked';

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
