# Decisions · sessions-pin-restore

- **The pin is Hermes' stored `pinned` flag, set with `session.mutate` (operation `sidebar`).** It is the WebSocket form of `PATCH /api/sessions/{id}`, and Hermes applies it to the whole compression lineage. Ortzi keeps no list of its own.
- **A session row that the gateway sends without `pinned` cannot be pinned.** An older gateway then offers no control that would fail.
- **An archived session has no pin control.** It is in no list until it is restored, and it keeps its pin through archive and restore.
- **Opening an archived session does not restore it.** Only "Restore" (and Undo) does.
- **A row of "Pinned" is laid out like a row of "Needs you":** face, title, mark at the end. It has no grey pin, because the section says it.
- **"Pin to top" is the first entry of the session menus,** as in the bot menus.
- **On the Mac, P on a focused row pins, and it is not one of the three key caps.** A session row keeps ↵ E R.
- **An archived chat keeps the running-tasks line and hides the request card and the queue.** Tasks can still run. The other two ask for input, which an archived session refuses.
- **The phone's home list stays at its top when "Pinned" appears,** else the new section would be above the screen.
- **A session archived elsewhere during a recording stops the microphone and keeps the note.** The composer, and with it the recording bar, is gone. The note is there again after "Restore".
- **An archived session that he opened is a place for Back and forward.** A session that he archives while it is listed is still skipped, as before.

## Pinned on the Mac rail

- **The owner's choice:** a pin button on the rail opens a panel, like "Needs you". The button has no count and no mark, and does not exist when nothing is pinned.
- **Both rail buttons share one component,** so hover, click, keyboard and "one panel at a time" behave the same.
- **A panel row shows the time of the last activity** as session rows do, so a session without one shows none.
- **A menu opened on a panel row keeps the panel open,** and a right click on a panel that hover opened holds it.
