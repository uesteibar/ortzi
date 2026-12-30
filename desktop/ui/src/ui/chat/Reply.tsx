// A reply's markdown as HTML. The HTML carries no handler: a press on the copy of a code block is
// heard here, and so is the check that says the code was copied.
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent } from 'react';
import { COPY_MARK, replyHtml } from './markdown';

/** How long the check stands in the place of the copy icon. */
const COPIED_MS = 1500;
const BUTTONS = `button[data-copy="${COPY_MARK}"]`;

export const Reply = memo(function Reply({ body }: { body: { markdown: string } }) {
  const html = replyHtml(body);
  // One object for one text: React writes the HTML again for every new one.
  const inner = useMemo(() => ({ __html: html }), [html]);
  const node = useRef<HTMLDivElement>(null);
  /** Which block was copied, counted from the first. An object, so that a second press counts. */
  const [copied, setCopied] = useState<{ at: number }>();

  // After every text too: a reply that grows is written again, and the check must stay.
  useLayoutEffect(() => {
    node.current!.querySelectorAll(BUTTONS).forEach((button, at) => {
      const done = at === copied?.at;
      button.classList.toggle('done', done);
      button.setAttribute('aria-label', done ? 'Copied' : 'Copy code');
    });
  }, [html, copied]);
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
