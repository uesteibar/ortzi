// The desktop keys of docs/design.md. Ctrl works wherever ⌘ does.
import { useEffect } from 'react';
import type { CoreStore } from '../core/store';
import { setColumnClosed } from './column/useColumn';
import { useCoreStore } from './core';
import { listKey } from './listKeys';
import { getPrefs } from './prefs';
import { toggleBots } from './rail/BotColumn';
import { botOf, hasSessions } from './roster';
import { escapeTop } from './useEscape';

const BOT_DIGIT = /^Digit([1-8])$/;

/** A bot without sessions has no column to close. */
function toggleSessions(store: CoreStore) {
  const { roster, openId } = store.getState();
  const bot = botOf(roster, openId);
  if (bot && hasSessions(bot)) setColumnClosed(bot.id, !getPrefs().closed[bot.id]);
}

function openBotChat(store: CoreStore, index: number) {
  const bot = store.getState().roster?.bots[index];
  if (bot) store.open(bot.chat.conversationId);
}

/** With nothing focused, what he types goes to the composer. */
function typeAnywhere(event: KeyboardEvent) {
  const printable = event.key.length === 1 && event.key !== ' ';
  if (!printable || event.ctrlKey || event.metaKey) return;
  const target = event.target as HTMLElement;
  if (target.matches('input, textarea') || target.isContentEditable) return;
  document.querySelector<HTMLElement>('[data-composer]')?.focus();
}

export function useShortcuts() {
  const store = useCoreStore();
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        if (escapeTop()) event.preventDefault();
        else if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
        return;
      }
      // AltGr arrives as Ctrl and Alt on some systems. It types characters.
      const mod = (event.metaKey || event.ctrlKey) && !event.altKey;
      const digit = mod ? BOT_DIGIT.exec(event.code) : null;
      if (digit) {
        event.preventDefault();
        openBotChat(store, Number(digit[1]) - 1);
      } else if (mod && !event.shiftKey && event.key.toLowerCase() === 'b') {
        event.preventDefault();
        toggleBots();
      } else if (mod && (event.key === '\\' || event.code === 'Backslash')) {
        event.preventDefault();
        toggleSessions(store);
      } else {
        listKey(event);
        typeAnywhere(event);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [store]);
}
