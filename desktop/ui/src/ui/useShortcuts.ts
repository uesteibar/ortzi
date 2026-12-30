// The desktop keys of docs/design.md, in one table. Ctrl works wherever ⌘ does.
import { useEffect } from 'react';
import type { CoreStore } from '../core/store';
import { archiveFocused, undoArchive } from './archive';
import { setColumnClosed } from './column/useColumn';
import { useCoreStore } from './core';
import { listKey } from './listKeys';
import { composerField, leaveEmptyDraft, newHere } from './newSession';
import { getPrefs } from './prefs';
import { toggleBots } from './rail/BotColumn';
import { hasColumn, shownBot } from './roster';
import { finder } from './screen';
import { escapeTop } from './useEscape';

/** A bot without a session or a project has no column to close. */
function toggleSessions(store: CoreStore) {
  const bot = shownBot(store.getState());
  if (bot && hasColumn(bot)) setColumnClosed(bot.id, !getPrefs().closed[bot.id]);
}

function openBotChat(store: CoreStore, index: number) {
  const bot = store.getState().roster?.bots[index];
  if (bot) store.open(bot.chat.conversationId);
}

/** The model chip opens and closes its popover. Without a composer the key is not for this. */
function toggleModel() {
  const chip = document.querySelector<HTMLElement>('[data-model-chip]');
  if (!chip) return false;
  chip.click();
}

interface Binding {
  /** The letter, as `event.key` gives it in lower case, or a `event.code`. */
  key: string;
  mod?: boolean;
  alt?: boolean;
  shift?: boolean;
  /** Also while the finder is open. */
  overFinder?: boolean;
  /** `false`: the key was not for this, and does what it would do without it. */
  run(store: CoreStore): void | boolean;
}

const toggleFinder = () => finder.set(finder.get() ? null : { mode: 'search' });

const newPlace = () => finder.set({ mode: 'places' });

// A browser keeps ⌘N for itself, hence the Alt forms. In the app the ⌘ forms reach the page.
const KEYS: Binding[] = [
  { key: 'k', mod: true, overFinder: true, run: toggleFinder },
  { key: 'n', mod: true, run: newHere },
  { key: 'n', alt: true, run: newHere },
  { key: 'n', mod: true, shift: true, run: newPlace },
  { key: 'n', alt: true, shift: true, run: newPlace },
  { key: 'm', mod: true, shift: true, run: toggleModel },
  { key: 'e', run: archiveFocused },
  { key: 'z', mod: true, run: undoArchive },
  { key: 'b', mod: true, run: toggleBots },
  { key: 'Backslash', mod: true, run: toggleSessions },
  ...Array.from({ length: 8 }, (_, index): Binding => ({
    key: `Digit${index + 1}`,
    mod: true,
    run: (store) => openBotChat(store, index),
  })),
];

function matches(binding: Binding, event: KeyboardEvent) {
  // AltGr arrives as Ctrl and Alt on some systems. It types characters.
  const mod = (event.metaKey || event.ctrlKey) && !event.altKey;
  const alt = event.altKey && !event.metaKey && !event.ctrlKey;
  if (mod !== !!binding.mod || alt !== !!binding.alt || event.shiftKey !== !!binding.shift) {
    return false;
  }
  // With Option the character changes, so there the place of the key counts.
  if (binding.alt) return event.code === `Key${binding.key.toUpperCase()}`;
  return event.key.toLowerCase() === binding.key || event.code === binding.key;
}

/** With nothing focused, what he types goes to the composer. */
function typeAnywhere(event: KeyboardEvent) {
  const printable = event.key.length === 1 && event.key !== ' ';
  if (!printable || event.ctrlKey || event.metaKey) return;
  const target = event.target as HTMLElement;
  if (target.matches('input, textarea') || target.isContentEditable) return;
  // An open menu keeps the keys.
  if (target.closest('[role="menu"]')) return;
  composerField()?.focus();
}

export function useShortcuts() {
  const store = useCoreStore();
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        if (escapeTop() || leaveEmptyDraft(store)) event.preventDefault();
        else if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
        return;
      }
      // A modal dialog keeps the keys.
      if (document.querySelector('dialog[open]')) return;
      const covered = finder.get() !== null;
      const binding = KEYS.find((b) => (!covered || b.overFinder) && matches(b, event));
      if (binding && binding.run(store) !== false) {
        event.preventDefault();
      } else if (!covered) {
        listKey(event);
        typeAnywhere(event);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [store]);
}
