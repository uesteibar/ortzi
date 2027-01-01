// Hears the keys of the keymap. Ctrl works wherever ⌘ does.
import { useEffect } from 'react';
import type { CoreStore } from '../core/store';
import { useCoreStore } from './core';
import { commandFor, control, isOurs, stopTurn, turnRuns } from './keymap';
import { composing } from './keys';
import { listKey } from './listKeys';
import { composerField, leaveEmptyDraft } from './newSession';
import { approvalsAwaited, finder, help } from './screen';
import { escapeFirst, escapeTop } from './useEscape';

/**
 * Where no letter is a command, as in a new session with nothing focused, what he types goes to the
 * composer.
 */
function typeInDraft(store: CoreStore, event: KeyboardEvent) {
  const printable = event.key.length === 1 && event.key !== ' ';
  if (!store.getState().draft || !printable || event.ctrlKey || event.metaKey) return;
  const target = event.target as HTMLElement;
  if (target.matches('input, textarea') || target.isContentEditable) return;
  // An open menu or drop-down keeps the keys.
  if (target.closest('[role="menu"], [data-typing]')) return;
  composerField()?.focus();
}

/** A held Esc that stopped a turn does nothing more: the focus and the text stay. */
let stopHeld = false;

/**
 * While a turn runs, Esc closes a layer if one is open and else stops the turn. `false`: the key was
 * not for this.
 */
function escapeTurn(store: CoreStore, event: KeyboardEvent) {
  if (!event.repeat) stopHeld = false;
  else if (stopHeld) return true;
  if (!turnRuns(store)) return false;
  // An input method keeps its Esc.
  if (composing(event)) return true;
  if (escapeTop()) return true;
  // A recording is on: Esc does there what it always did.
  if (control('voice-send') || document.querySelector('dialog[open]')) return false;
  // A held key stops nothing.
  if (!event.repeat) stopHeld = stopTurn(store);
  return true;
}

/** With no turn: Esc leaves a field first, and closes a layer second. */
function escape(store: CoreStore, event: KeyboardEvent) {
  if (escapeTurn(store, event)) return event.preventDefault();
  if (!composing(event) && escapeFirst()) return event.preventDefault();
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
  if (composing(event) || document.querySelector('dialog[open]')) return false;
  const found = commandFor(event, first);
  if (!found) return false;
  // A key that is held down does its thing once, unless it is one that goes on.
  if ((!event.repeat || found.repeats) && found.run!(store, event) === false) return false;
  event.preventDefault();
  return true;
}

/** These alone are not yet something that he does. */
const MODIFIERS = new Set(['Shift', 'Control', 'Alt', 'Meta']);

/** Ends the wait of `approvalsAwaited` once he does something else or goes elsewhere. */
function useEndOfWait(store: CoreStore) {
  const awaited = approvalsAwaited.use();
  useEffect(() => {
    if (awaited === null) return;
    const end = () => approvalsAwaited.set(null);
    const pressed = (event: KeyboardEvent) => {
      // The same key again still waits.
      if (!MODIFIERS.has(event.key) && commandFor(event, false)?.id !== 'approvals') end();
    };
    const moved = () => {
      const { openId, draft } = store.getState();
      if (openId !== awaited || draft) end();
    };
    const unsubscribe = store.subscribe(moved);
    window.addEventListener('keydown', pressed, true);
    window.addEventListener('pointerdown', end, true);
    window.addEventListener('wheel', end, { capture: true, passive: true });
    window.addEventListener('blur', end);
    return () => {
      unsubscribe();
      window.removeEventListener('keydown', pressed, true);
      window.removeEventListener('pointerdown', end, true);
      window.removeEventListener('wheel', end, true);
      window.removeEventListener('blur', end);
    };
  }, [store, awaited]);
}

export function useShortcuts() {
  const store = useCoreStore();
  useEndOfWait(store);
  useEffect(() => {
    const before = (event: KeyboardEvent) => {
      if (isOurs(event)) event.preventDefault();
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
