# Decisions · mac-look

How the Mac builds the look and the signs of mock round 4.

**The signs**

- **The signs and the sliding rows move by script (Web Animations), not by CSS transitions.** When a bot moves up, React takes other rows out of the page and puts them back, and a CSS transition that runs in one of them ends there at once. A script animation goes on.
- **A change during another starts from where the sign is now.** The current values are read before the running animations end.
- **The capsule and its hole are in the same drawing as the picture**, so the gap is always 2 px. The dots and the stem are small drawings of their own, so that their endless breath costs no layout and no paint.
- **The capsule keeps its last colour while it goes away.**
- **Every kind of face becomes one picture** (`data:` only, so the content policy stays as it is). It is measured once on a canvas and kept by its address. A new picture shows when it is measured, and the old one stays until then.
- **WebKit can leave out frames in the first 1.5 s after a cold start.** It is the first load of the variable font: it is gone without the font, and the app did the same before this change. Nothing is done about it.

**Where `docs/design.md` leaves it open**

- The menu, search and "+" stay in one group under the window buttons. The mock puts them beside the buttons, where the strip that drags the window is.
- The window buttons stand 3 px further right, in the middle of the 80 px rail.
- In a session row the sign and the time share one place, 21 px wide at least. The title does not move when the state changes.
- A focused row shows its key caps before the sign, and in place of the time.
- A row under the pointer shows the archive button in place of the sign too.
- The number in the rail has a 2 px ring in the colour of what is under it.
- The bots do not slide when the column changes between rail and list, or when a pin brings or takes the heading "Bots": then all rows move at once.
- While he renames a session, its row has no sign.
