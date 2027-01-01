# Writes that another device undoes, and reads before the mark

**The gateway fact.** Hermes sends `sessions.changed` at most every 2 s, and it compares the session rows with those of the last event that it sent. A write that is undone within that window leaves the rows as they were, and no event follows. The client that made the write has usually read the roster in between, so it keeps showing its own write while the gateway has another state.

**The core reads once more.** After each session write that the gateway takes (pin, archive and restore, name, read mark, model and effort), the core reads that bot's part of the roster again 4 s later: the 2 s of the window, the 0.5 s between two looks of the gateway, and room for a slow one. Later writes move that one read further off. A change after that is told as usual.

**That read has to be able to move things.** A listing moves the archive state and the read mark only when it says something new. Once the gateway has taken a write of this app, what it said before counts as new again: for the archive state the value written is the one last heard, and the read mark last heard is forgotten. A listing that was asked for before the answer still says nothing of either.

**What stays open.** Writes of other clients alone, undone within the window while this app reads between them, are still not told. The app learns of them at the next change of that bot's sessions, or at a new connection. A change of the gateway would be needed, and Ortzi uses the stock one.

**What he read is seen.** When he reads a chat, or marks it read, its rows that arrive later do not make it unread again, although the gateway's mark that the core holds can be older.
