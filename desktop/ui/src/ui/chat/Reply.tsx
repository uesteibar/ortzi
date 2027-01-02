// A reply's markdown as HTML. The HTML carries no handler: a press on the copy of a code block is
// heard here, and so is the check that says the code was copied.
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent } from 'react';
import { COPIED_MS } from './copy';
import { COPY_MARK, replyHtml, type Words } from './markdown';

/** How long the check stands in the place of the copy icon. */
const BUTTONS = `button[data-copy="${COPY_MARK}"]`;

interface Props {
  body: Words;
  /** How many characters are on the soft edge of a reply that comes in, and how many of those
   *  stand after this text. */
  edge?: number;
  past?: number;
}

export const Reply = memo(function Reply({ body, edge = 0, past = 0 }: Props) {
  const html = replyHtml(body);
  // One object for one text: React writes the HTML again for every new one.
  const inner = useMemo(() => ({ __html: html }), [html]);
  const node = useRef<HTMLDivElement>(null);
  /** Which block was copied, counted from the first. An object, so that a second press counts. */
  const [copied, setCopied] = useState<{ at: number }>();

  /** The text that the soft edge was last put into. */
  const edged = useRef<string>(undefined);
  useLayoutEffect(() => {
    // The same text still has the last edge in it. A new one React has just written.
    if (edged.current === html) node.current!.innerHTML = html;
    edged.current = edge > past ? html : undefined;
    if (edge > past) softEdge(node.current!, edge, past);
  }, [html, edge, past]);

  // After every text too: a reply that grows is written again, and the check must stay.
  useLayoutEffect(() => {
    node.current!.querySelectorAll(BUTTONS).forEach((button, at) => {
      const done = at === copied?.at;
      button.classList.toggle('done', done);
      button.setAttribute('aria-label', done ? 'Copied' : 'Copy code');
    });
  }, [html, edge, past, copied]);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(undefined), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  const press = (e: MouseEvent) => {
    const button = (e.target as Element).closest(BUTTONS);
    if (!button) return;
    const at = [...node.current!.querySelectorAll(BUTTONS)].indexOf(button);
    // The fence ends the last line with a break that is no part of the code.
    const code = button.parentElement!.querySelector('pre')!.textContent!.replace(/\n$/, '');
    // A copy that is refused says nothing, and shows no check.
    void navigator.clipboard?.writeText(code).then(
      () => setCopied({ at }),
      () => {},
    );
  };

  return <div className="body" ref={node} onClick={press} dangerouslySetInnerHTML={inner} />;
});

/** Makes the words of the last `edge` characters lighter: full ink at the oldest, none at the
 *  newest. `past`: how many of those characters stand after this text. */
function softEdge(root: Node, edge: number, past: number) {
  // A formula is drawn whole: MathML holds no span.
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, (node) =>
    node.parentElement?.closest('math') ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
  );
  const texts: Text[] = [];
  while (walk.nextNode()) texts.push(walk.currentNode as Text);
  /** How far from the newest character the one at hand is. */
  let behind = past;
  for (let i = texts.length - 1; i >= 0 && behind < edge; i--) {
    const node = texts[i]!;
    const keep = Math.max(0, node.length - (edge - behind));
    const words = node.data.slice(keep).split(/(\s+)/);
    const out: (string | HTMLElement)[] = [];
    for (let w = words.length - 1; w >= 0; w--) {
      const word = words[w]!;
      // Spaces stay bare: a table allows no element where its line breaks are.
      if (!word.trim()) out.unshift(word);
      else {
        const span = document.createElement('span');
        span.textContent = word;
        span.style.opacity = String(Math.min(1, (behind + word.length / 2) / edge));
        out.unshift(span);
      }
      behind += word.length;
    }
    node.replaceWith(node.data.slice(0, keep), ...out);
  }
}
