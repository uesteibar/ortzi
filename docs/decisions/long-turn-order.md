# Decisions · long-turn-order

A turn can have more stored rows than one page of 200. The held page then has no row of the message
that started the turn, and every saved row was matched to its turn through that row. While the turn
ran, its rows showed as older history above the bubble. When it ended, the live turn stayed on the
screen beside the stored one.

- **A place stands for a message that is not held.** All held rows are of a turn that the gateway
  runs when they reach past what was there before it, none of them begins a turn, and there are
  older rows. A number before the first held row then stands for its message.
- **The end of the turn names its rows.** `persisted_turn` has `user_row_id` and `user_row_ids`, in
  1.0.5 and in 1.1.2. A held row with the submission id of the turn comes first. The named id is for
  a message that is older than the held rows.
- **What the core keeps of the turn waits there for its rows.** Nothing of the live turn stays beside
  the stored rows, and a steer whose row is older is not called "Not sent".
- **No larger page.** Opening a chat reads what it read before, also while a long turn runs.
- **The end of a long turn is read back to its message, and taken at once.** The newest page alone
  would take the message and the first replies off the screen (product rule 2). When a newest page
  would take something of an ended turn away, the core reads the rows before it, 25 pages at most,
  puts them in front of it and applies all of it as one page. It asks this of the rows, so it also
  holds for a chat that was opened mid-turn and for a turn whose end was lost with the connection.
  A turn that the newest page holds costs no read.
  - Nothing changes on screen while the reads are on their way.
  - If one of them fails, nothing of the page is applied. The screen keeps what it showed, and the
    next read of the chat tries again.
  - One read back runs at a time for a chat. Newest rows that arrive meanwhile are asked for again
    when it is done.
  - The next message does not drop an ended turn whose stored rows are still to be read.
- **One scroll up reads on, up to 25 pages, while a page shows nothing above the chat.** A page of a
  long turn is mostly calls, which fold into its "Worked" line. The shells ask again only when the
  first line changes, so such a page stopped the scroll. This was so before for a finished turn.
- **A shorter read keeps what is held before it.** In a long turn the newest page can begin at the
  same message as the held rows and go back less far, and a read after a reconnect asks for 40 rows.
  The older steps and the cursor to the rows before them stay.
- **The steps stay in the order that they ran.** The held rows have the newest ones. What this device
  saw before them comes first.

Limits

- A chat opened while a long turn runs shows the newest page, with the message of the turn above it.
  What was said between is one scroll up, or shows when the turn ends.
- Until the reads of an ended long turn are back, its last reply still shows as arriving and it has
  no "worked" line. After a failed read this lasts until the next read of the chat: a change in it,
  a reconnect, or opening it again.
- The gateway counts the page limit in stored messages, and a tool call is two of them. One ask
  reads 25 older pages at most: with the newest page, about 5,000 messages or 2,500 tool calls. A
  longer turn gets the page as it is after them, so its message can leave the screen, and the shells
  may not ask for more until the chat is opened again.
- A turn taken up before its own message is stored, right after a long turn, can hide the rows of
  that turn until the next read. The held rows of a chat opened mid-turn look the same to the core,
  and there they are the rows of the running turn. The gateway stores the message when the turn
  starts, so the moment is short.
- A receipt that stood among rows that are not held comes back at the place of the message of the
  turn, so it can show below what was said after it once older rows are here.
- The "worked" line of a turn that is not all held says "Worked", without a number, as before.
