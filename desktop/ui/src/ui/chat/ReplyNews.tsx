// A new reply is said once, when it is whole. The list itself says nothing: its rows come and go as
// he scrolls, and a reply grows while it streams.
import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { Item } from '../../core/types';
import { useCore } from '../core';
import { replyHtml } from './markdown';
import { newReplies } from './news';

/** Long enough to be taken up. Then the words go, so that who reads the page does not meet them twice. */
const HEARD_MS = 7_000;

const words = (html: string) => new DOMParser().parseFromString(html, 'text/html').body.textContent;

export function ReplyNews({ items }: { items: readonly Item[] }) {
  const botName = useCore((s) => s.conversation!.botName);
  /** What was there when the chat opened is not news. */
  const was = useRef(items);
  const [news, setNews] = useState<readonly Item[]>([]);
  useEffect(() => {
    const fresh = newReplies(was.current, items);
    was.current = items;
    if (fresh.length) setNews(fresh);
  }, [items]);
  useEffect(() => {
    if (!news.length) return;
    const timer = setTimeout(() => setNews([]), HEARD_MS);
    return () => clearTimeout(timer);
  }, [news]);
  // Outside the chat: there its words would stand twice.
  return createPortal(
    <div className="unseen unsaid" aria-live="polite">
      {news.map(
        ({ id, body }) =>
          body.type === 'reply' && <p key={id}>{`${botName}: ${words(replyHtml(body)).trim()}`}</p>,
      )}
    </div>,
    document.body,
  );
}
