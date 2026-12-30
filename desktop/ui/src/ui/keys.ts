export const MAC =/Mac|iPhone|iPad/.test(navigator.platform);

/** How a shortcut reads here: ⌘B on a Mac, Ctrl B elsewhere. Both chords work everywhere. */
export const chord = (key: string) => (MAC ? `⌘${key}` : `Ctrl ${key}`);

export const shiftChord = (key: string) => (MAC ? `⇧⌘${key}` : `Ctrl ⇧${key}`);
