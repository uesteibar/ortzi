export const MAC =/Mac|iPhone|iPad/.test(navigator.platform);

/**
 * The key is an input method's: it composes characters, and its Enter sends and takes nothing.
 * WebKit sends the Enter that ends a composition after `compositionend`, and says so by the key
 * code only.
 */
export const composing = (event: KeyboardEvent) => event.isComposing || event.keyCode === 229;

/** For the `onKeyDown` of a form, which Enter in a field would submit. */
export function holdComposing(event: { key: string; nativeEvent: KeyboardEvent; preventDefault(): void }) {
  if (event.key === 'Enter' && composing(event.nativeEvent)) event.preventDefault();
}

/** How a shortcut reads here: ⌘B on a Mac, Ctrl B elsewhere. Both chords work everywhere. */
export const chord = (key: string) => (MAC ? `⌘${key}` : `Ctrl ${key}`);

export const shiftChord = (key: string) => (MAC ? `⇧⌘${key}` : `Ctrl ⇧${key}`);
