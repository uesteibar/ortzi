// A bot's reply is markdown from outside the app: it is parsed, then cleaned, before it is drawn.
import DOMPurify from 'dompurify';
import { marked } from 'marked';

let purify: typeof DOMPurify | undefined;

function cleaner() {
  if (!purify) {
    purify = DOMPurify(window);
    purify.addHook('afterSanitizeAttributes', (node) => {
      if (!node.hasAttribute('href')) return;
      node.setAttribute('target', '_blank');
      node.setAttribute('rel', 'noopener noreferrer');
    });
  }
  return purify;
}

export function renderMarkdown(markdown: string): string {
  return cleaner().sanitize(marked.parse(markdown, { async: false }), {
    FORBID_TAGS: ['form', 'input', 'style'],
    FORBID_ATTR: ['style'],
  });
}
