# Decisions · task-full-command

- **The core puts the whole command on the task (`detail`, `detailCut`); the shells only draw it.** `process.list` sends 200 characters of a command, so the core completes it from what it already holds: the `terminal` calls of the loaded transcript rows and the `tool.start` / `tool.complete` events.
- **A command is matched by the process id when a finished call named it, else by its start.** With two known commands of the same 200 characters nothing is guessed.
- **No extra gateway call and no extra history page.** A command whose call is in an older page, or was made by a sub-agent, stays cut and says so.
- **A full command that was found is kept while the process is listed.** A later, ambiguous call does not take it away.
- **Only the row's own line opens and closes it.** A press or a drag in the open text is for selecting it.
- **The open text is white with a hairline on Android, where the tray is already sunk, and sunk on the desktop.**
- **On Android the tray is measured after the composer and the queue.** A tall list scrolls; it cannot push them off the screen. With the keyboard up and a long command open, the list can take the whole transcript area until the row or the list is closed.
- **With gateway tool progress off, history alone is used.** A process listed before its own call is in the history can then take an older call's text, if both start with the same 200 characters.
