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
