# Four small fixes on the Mac

## The window keeps its size and place

- Tauri's window-state plugin, with three things kept: size, place and maximized. Full screen is not
  kept.
- Without a kept state the window opens as `tauri.conf.json` says.
- The plugin keeps the size in the screen's own pixels. On a denser screen that can come out under
  the minimum size, so the app raises it to the minimum at start.
- A kept place is used only when a corner of the window is on a screen that is there now. Else the
  system places the window.
- Known limit, seen on X11: after a restart, a maximized window that is unmaximized keeps the
  maximized size. The plugin takes the resize before the window says that it is maximized.

## PageUp, PageDown and ⌘↑

- A page is seven eighths of the view, without motion, as a browser scrolls. A held key goes on.
- The help sheet names them "Page up", "Page down" and "Oldest loaded message", above "Newest
  message". The finder does not offer them.
- They scroll the chat from the composer, from a row of the bots or sessions, and with nothing
  focused. A dialog, the finder, a menu, a list or a popover that is open keeps them, and so does
  another text field.

## Enter during an input-method composition

- One test says what an input method's key is: `isComposing`, or the key code 229, which is all
  that WebKit says about the Enter that ends a composition.
- The forms (connect, a secret, a login) stop that Enter before the browser submits them.
