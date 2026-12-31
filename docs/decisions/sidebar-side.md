# Decisions · sidebar-side

The sidebar at the right, and Settings, on the Mac.

- **The DOM order is the same on both sides; CSS places the columns.** So the chat does not mount again when the side changes. Tab order therefore stays bots, sessions, chat on both sides.
- **The side is a preference of the device** (`side` in `Prefs`). Anything stored that is not `right` is left.
- **A panel or a hover card that is open closes when the side changes**, so that none stays at the old place.
- **Settings is one panel with its rows**, with no registry of settings. It replaced the popover of the Ortzi mark.
- **The app menu has one module.** "Settings…" is in every build and "Check for updates…" only with the updater. The menu is set on macOS only, so the other systems keep their window without a menu bar. The id of an item is the name of the event that the window hears.
- **⌘, may reach the page and the menu.** Both only open the panel, so twice does not close it.

**Where `docs/design.md` leaves it open**

- On the Connect screen the menu item opens Settings without the Gateway section.
- The demo's section is headed "Demo" and its row says "Made-up bots and sessions".
- While Settings is open it keeps the keys, as every modal panel does: ⌘+ and ⌘− act again after it closes. The panel has its own buttons for the size.
