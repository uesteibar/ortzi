// The Mac app has no title bar of its own: its window buttons sit over the top of the bots column
// (`desktop/app/tauri.conf.json`), and the top strip of each column drags the window. A browser and
// the other systems keep what they have.
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

const MAC_FRAME = isTauri() && /Mac/.test(navigator.platform);

/** For a strip that drags the window. "deep" drags by all of it, and leaves a press on a control to
 * the control. A double click zooms. */
export const dragStrip = MAC_FRAME ? { 'data-tauri-drag-region': 'deep' } : {};

/** A strip of its own, where a screen has no header to drag by. */
export function TopStrip({ className }: { className: 'winbar' | 'winstrip' }) {
  return MAC_FRAME ? <div className={className} {...dragStrip} /> : null;
}

/** In full screen the system hides the window buttons, and the page closes their space. */
export function followFullScreen() {
  if (!MAC_FRAME) return;
  const shown = getCurrentWindow();
  const read = async () => {
    document.documentElement.toggleAttribute('data-fullscreen', await shown.isFullscreen());
  };
  // The window changes its size on the way into full screen and on the way out.
  void shown.onResized(read);
  void read();
}
