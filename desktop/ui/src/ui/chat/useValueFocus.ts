// A card that asks for a value has the cursor. From the composer a key or a password would go to
// the bot, so while the composer is empty nothing but he himself puts the cursor there: not the
// card that comes, nor a layer that closes and gives the focus back, nor a key.
import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react';

/** The first field of the card that he has not filled. */
function valueField() {
  const fields = [...document.querySelectorAll<HTMLInputElement>('[data-value]')];
  return fields.find((field) => !field.value) ?? fields[0];
}

const isFree = (at: Element | null) => !at || at === document.body;

/**
 * `asks` is the id of the card that asks for a value, if one does. `holds`: the composer has
 * something in it, and keeps the cursor. Gives what the composer does when it gets the focus
 * with nothing in it.
 */
export function useValueFocus(
  composer: RefObject<HTMLTextAreaElement | null>,
  asks: string | undefined,
  holds: boolean,
) {
  /** The last thing he did was to go into the composer, by a press on it or with Tab. */
  const himself = useRef(false);
  const asked = useRef<string>(undefined);

  useEffect(() => {
    if (!asks) return;
    himself.current = false;
    const press = (event: PointerEvent) => {
      himself.current = event.target === composer.current;
    };
    const key = (event: KeyboardEvent) => {
      himself.current = event.key === 'Tab' && !event.altKey && !event.ctrlKey && !event.metaKey;
    };
    // He may go to another window to copy the value, and comes back to paste it.
    const left = () => {
      himself.current = false;
    };
    window.addEventListener('pointerdown', press, true);
    window.addEventListener('keydown', key, true);
    window.addEventListener('blur', left);
    return () => {
      window.removeEventListener('pointerdown', press, true);
      window.removeEventListener('keydown', key, true);
      window.removeEventListener('blur', left);
    };
  }, [composer, asks]);

  useLayoutEffect(() => {
    const before = asked.current;
    asked.current = asks;
    const at = document.activeElement;
    if (asks && !holds) {
      // The row that he opened the conversation with gives the focus up. Any other control keeps it.
      const mine = isFree(at) || at === composer.current || at!.matches('[data-row][aria-current]');
      if (mine) valueField()?.focus();
    } else if (!asks && before && isFree(at)) composer.current?.focus();
  }, [composer, asks, holds]);

  return () => {
    const his = himself.current;
    himself.current = false;
    if (asks && !holds && !his) valueField()?.focus();
  };
}
