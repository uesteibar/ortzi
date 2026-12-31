// The size of the text of a chat: ⌘+, ⌘− and ⌘0. The style reads it from one variable, which the
// messages, the code, the tables, the days and the field of the composer use. The lists, the bars
// and the menus keep their size.
import { getPrefs, type Prefs, setPrefs } from './prefs';

/** The steps, in px. */
export const SIZES = [13, 14, 15, 16, 17, 19, 21, 24];
const USUAL = 15;

/** What is stored is taken only if it is one of the steps. */
export const textSize = ({ textSize: stored }: Prefs) =>
  stored !== undefined && SIZES.includes(stored) ? stored : USUAL;

export const showTextSize = () =>
  document.documentElement.style.setProperty('--chat-text', `${textSize(getPrefs())}px`);

/** One step larger (1), one smaller (-1), or back to the usual size (0). */
export function stepText(by: -1 | 0 | 1) {
  const at = SIZES.indexOf(textSize(getPrefs()));
  const next = by ? SIZES[Math.min(SIZES.length - 1, Math.max(0, at + by))]! : USUAL;
  setPrefs(() => ({ textSize: next }));
  showTextSize();
}
