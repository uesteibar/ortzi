# Bot chats in the finder's "Recent"

Approved by the owner on pictures, 2027-01-02. Before, "Recent" took only sessions, so a bot chat
with fresh activity never showed there.

- Without a query, "Recent" holds the five chats that were active last over all bots, sessions and
  bot chats together, the latest first, none archived, of those that are not in "Waiting for you"
  (`finder-waiting.md`).
- A bot chat in "Recent" or in "Waiting for you" shows once: it leaves "Bot chats". The others stay
  there in their order.
- A bot chat with no activity does not count as recent.
- With a query nothing changes, and the rows look as before.
- The core decides it (`search` in `core/src/project.rs`), so both apps show the same.

"No activity" is a bot chat without a time: a bot that has no bot chat yet. A gateway gives a bot
chat that holds no message the time at which it was made, so that one counts from then.
