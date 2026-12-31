// The rail explains itself on hover and on keyboard focus. The first card waits a moment; the
// next face shows its card at once.
import { useEffect, useMemo, useRef, useState } from 'react';
import { usePrefs } from '../prefs';

const SHOW_MS = 140;
const HIDE_MS = 90;

export interface Card {
  botId: string;
  /** The face it belongs to. */
  anchor: DOMRect;
}

export interface CardHandlers {
  enter(botId: string, row: HTMLElement): void;
  focus(botId: string, row: HTMLElement): void;
  leave(): void;
  /** A click answers the question the card would answer. It stays away until the pointer leaves. */
  click(botId: string): void;
}

export function useRailCard() {
  const [card, setCard] = useState<Card | null>(null);
  const timer = useRef<number>(undefined);
  const muted = useRef<string | null>(null);
  const shown = useRef(false);

  const [handlers, hide] = useMemo(() => {
    const set = (next: Card | null) => {
      shown.current = next !== null;
      setCard(next);
    };
    const show = (botId: string, row: HTMLElement) => {
      if (muted.current !== botId) set({ botId, anchor: row.getBoundingClientRect() });
    };
    const hide = () => {
      clearTimeout(timer.current);
      set(null);
    };
    const handlers: CardHandlers = {
      enter(botId, row) {
        if (muted.current !== botId) muted.current = null;
        clearTimeout(timer.current);
        if (shown.current) show(botId, row);
        else timer.current = window.setTimeout(() => show(botId, row), SHOW_MS);
      },
      focus(botId, row) {
        if (row.matches(':focus-visible')) show(botId, row);
      },
      leave() {
        muted.current = null;
        clearTimeout(timer.current);
        timer.current = window.setTimeout(() => set(null), HIDE_MS);
      },
      click(botId) {
        hide();
        muted.current = botId;
      },
    };
    return [handlers, hide] as const;
  }, []);

  // The face moves with the window's size and with the side of the sidebar.
  const side = usePrefs((p) => p.side);
  useEffect(() => {
    window.addEventListener('resize', hide);
    return () => {
      window.removeEventListener('resize', hide);
      hide();
    };
  }, [hide, side]);

  return { card, handlers, hide };
}
