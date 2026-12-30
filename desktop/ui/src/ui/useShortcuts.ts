// Hears the keys of the keymap. Ctrl works wherever ⌘ does.
import { useEffect } from 'react';
import type { CoreStore } from '../core/store';
import { useCoreStore } from './core';
import { commandFor, isTravel } from './keymap';
import { listKey } from './listKeys';
import { composerField, leaveEmptyDraft } from './newSession';
import { finder, help } from './screen';
import { escapeTop } from './useEscape';

/**
 * Where no letter is a command, as in a new session with nothing focused, what he types goes to the
 * composer.
 */
function typeInDraft(store: CoreStore, event: KeyboardEvent) {
  const printable = event.key.length === 1 && event.key !== ' ';
  if (!store.getState().draft || !printable || event.ctrlKey || event.metaKey) return;
  const target = event.target as HTMLElement;
  if (target.matches('input, textarea') || target.isContentEditable) return;
  // An open menu keeps the keys.
  if (target.closest('[role="menu"]')) return;
  composerField()?.focus();
}

/** Esc leaves a field first, and closes a layer second. */
function escape(store: CoreStore, event: KeyboardEvent) {
  const at = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  // A filter with text in it clears first: that is the layer of this field.
  const field =
    at?.matches('[data-composer], [data-filter]:placeholder-shown') && !help.get() && !finder.get();
  if (field) {
    // Leaving the field of an empty draft leaves the draft with it.
    if (!(at === composerField() && leaveEmptyDraft(store))) at!.blur();
    event.preventDefault();
  } else if (escapeTop() || leaveEmptyDraft(store)) event.preventDefault();
  else at?.blur();
}

/** `true` when the key was a command's. */
function command(store: CoreStore, event: KeyboardEvent, first: boolean) {
  // A modal dialog keeps the keys.
  if (event.isComposing || document.querySelector('dialog[open]')) return false;
  const found = commandFor(event, first);
  if (!found) return false;
  // A key that is held down does its thing once.
  if (!event.repeat && found.run!(store, event) === false) return false;
  event.preventDefault();
  return true;
}

export function useShortcuts() {
  const store = useCoreStore();
  useEffect(() => {
    const before = (event: KeyboardEvent) => {
      if (isTravel(event)) event.preventDefault();
      if (command(store, event, true)) event.stopPropagation();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') return escape(store, event);
      if (command(store, event, false) || document.querySelector('dialog[open]')) return;
      if (finder.get() || help.get()) return;
      if (!listKey(event)) typeInDraft(store, event);
    };
    window.addEventListener('keydown', before, true);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', before, true);
      window.removeEventListener('keydown', onKey);
    };
  }, [store]);
}
