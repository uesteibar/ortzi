# Decisions · listing-and-races

## The kept roster at the end of a run

- **The first whole listing of a run is written at once.** Before, it waited for the 2 s gap of `kept-roster.md`: a quit or a kill in that time left no file, or the file of the run before.
- **A quit of the Mac app calls `finish`.** A quit ends the process and drops nothing, so "when the core is dropped" never happens there.
- **A partial first roster is still not written.** Until a first whole listing was ever in, a quit leaves no kept list.

## ⇧⌘A on a chat that was just opened

- **The core forgets the chat's switch as the chat opens**, before the first snapshot, not when the engine gets to the load. So an old value is not on screen for the first 40 ms, and no page opens on it and falls back to the card.
- **One waiting key, in the shell.** The chat that it was pressed for is held (`approvalsAwaited`), and its composer opens the page when the approvals are there, also when the chat itself was still on its way. No queue of keys, and only for this key: the other two of the drop-down have nothing to wait for.
- **What ends the wait:** another chat or a draft, any other key, a press of the mouse, a scroll of the wheel, or the window losing the focus. The same key again does not end it: he presses it again when nothing came. There is no time limit.
- **Drafts are as before.** The brief is about a chat that opens again.

## A chat that is closed before it was read stays read

- **The failing test was the test's own fault.** The fake gateway did not store a read mark that it took, so its next listing said "unread" again. Hermes stores it. The fake stores it now.
- **One fault of the app was next to it.** Closing a chat whose rows had not come told the gateway "read", but here only the rows that the core held counted, and it held none. The rows then came and marked the chat unread on this device. "Read" now also covers what the roster had listed for the session.
- **It is recorded as he closes,** not when the engine gets to the order, so that a page of rows which the engine takes first cannot undo it.

## A quit, or a closed core, does not drop what he wrote

- **The engine knows which writes of his are on their way:** messages, stops, answers, marks, pins, names, archives, picks and new sessions. Reads are not waited for, but the one that follows a read mark.
- **`finish()` waits for them,** behind what he asked for before it, for 5 seconds at most, and then writes the kept roster. In a gap that holds something of his it waits too; with no gateway the writes have failed already and it returns at once.
- **A core that is closed goes on sending.** Its engine ends once the writes under way are done; each call keeps its own time limit. This covers the phone closing its core and the Mac app changing gateway, with no call of theirs. For that, a request holds the core until the engine has taken it, so closing the core right after asking drops nothing.
- **Who calls `finish()`:** the Mac app as it quits, and `ortzi send` and `ortzi open` before they exit. `serve` runs until it is killed.
- **Not covered:** a process that is killed, and the files of a message that are still uploading at a quit.

## Every session is listed, however many rows the gateway holds

- **All of them are read, page by page.** The roster and the finder keep working from one whole list, so no screen changes. A reading of 500 rows or fewer of UI sources is one request, as before.
- **The gateway is asked for the UI sources only.** Rows of cron and of chat platforms no longer take room. A session of another source that waits for him is no longer attached either: it was never shown.
- **Rows that move between two pages:** pages overlap by 50 rows, for rows that went, and the first page is read once more, for a session with news. A row that is missed in spite of this comes with the next change, which the gateway tells.
- **A change of one bot reads only that bot,** also past 500 rows: a bot read alone now shows the same rows as a reading of all of them, so the core counts no rows any more.
- **The project of an old session is not covered.** The gateway's project tree covers the latest 2000 sessions of a bot (`session_limit`, its default). An older one is listed, with no project.
- **The cost grows faster than the list.** For a page further back the gateway reads all the rows before it again. A gateway with thousands of sessions of his own takes longer for its first roster.

