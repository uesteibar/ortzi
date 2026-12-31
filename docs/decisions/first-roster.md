# Decisions · first-roster

## The core

- **A start shows the roster in two parts:** first the bots, their projects and sessions, then everything else of the same reading. `online` comes with the first, so he can open a chat and write.
- **Only while no roster was shown.** A later listing and a reconnect apply in one piece: a listing without statuses would take away marks and cards that are there.
- **The first part owes what the listing owes.** The start time and what was read count only once a whole listing is in. So when the rest fails, the next one still reads the bot chats, and what was there at start still counts as read.
- **What he did in between stands.** A chat that he opened keeps its read mark. A request, a turn, a rename, an archive or a pin that is newer than the reading is not undone.
- **A listing carries the number of its connection.** Parts that come after the link is gone are dropped.
- **Calls that wait for nothing go out together:** profiles with sessions, the statuses of the bots, the attaches of the waiting sessions, and the pages of the bot chats with what is at work. The poll still asks one bot after the other: nothing waits for it.
- **The first listing starts with the connection,** not at the next tick.
- **`wait_online` waits for the whole roster.** The CLI asks once, and would otherwise print a roster without marks.
