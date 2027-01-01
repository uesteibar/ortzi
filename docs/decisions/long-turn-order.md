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
- **No larger page and no walk to the start of a turn.** Opening a chat reads what it read before.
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
  What was said between is one scroll up.
- When a long turn ends, each device shows the newest page of the stored rows. The message of the
  turn leaves the screen, also where it was sent, and one scroll up reads to it. To keep it there
  would take more reads at the end of each long turn.
- One ask reads 25 pages at most, about 5,000 stored rows. For a turn longer than that the shells
  may not ask again until the chat is opened again.
- A turn taken up before its own message is stored, right after a long turn, can hide the rows of
  that turn until the next read.
- A receipt that stood among rows that are not held comes back at the place of the message of the
  turn, so it can show below what was said after it once older rows are here.
- The "worked" line of a turn that is not all held says "Worked", without a number, as before.
