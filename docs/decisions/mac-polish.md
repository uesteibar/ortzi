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

## What VoiceOver hears

- The list of messages is a `log` named "Messages" with its live announcements off. Its rows come and
  go as he scrolls and a reply grows while it streams, so a live list would not stop talking.
- A new reply is said once, when it no longer grows, as "<bot>: <its words>", by a hidden polite
  region outside the chat. The words leave that region after 7 seconds.
- A message from another bot, the quiet line of a command, a receipt and the status line are not
  said. Subagents say their ends as before.
- Each message names who says it, hidden: the bot's name, or "You". A message from another bot and
  the line of a command say on their own line what they are. Receipts, subagent lines, days and the
  status line have no speaker.
- A request card that comes while its chat is open is an alert with the title only. The card keeps
  its group, and the time it has waited is not said. A card that waits when the chat opens is not
  said.
