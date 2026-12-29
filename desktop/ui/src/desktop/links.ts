// The window has no tabs: a link in a reply goes to the system's browser, which the app opens.
import { invoke } from '@tauri-apps/api/core';
import { showToast } from '../ui/archive';

export function openLinksOutside() {
  const follow = (event: MouseEvent) => {
    const link = (event.target as Element).closest('a[href], area[href]');
    if (!link) return;
    // The webview itself does nothing with the link.
    event.preventDefault();
    // The right button asks for a menu, not for the page.
    if (event.button === 2) return;
    invoke('open_link', { url: link.getAttribute('href') }).catch((reason) =>
      showToast({ label: String(reason) }),
    );
  };
  document.addEventListener('click', follow);
  document.addEventListener('auxclick', follow);
}
