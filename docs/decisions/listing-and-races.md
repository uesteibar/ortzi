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
