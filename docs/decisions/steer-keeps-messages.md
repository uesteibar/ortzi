# Decisions · steer-keeps-messages

A steer and the receipt of an answered request split a reply. In a turn that was not heard from its
start, the events no longer hold the earlier messages and only the stored rows do. The split
dropped those rows, so what was on screen above it was gone until the turn was stored.

- **A split turn reads its rows like any other.** It needs them under the same two conditions:
  something was missed, and the turn is one-shot or was not heard from its start.
- **The split remembers the newest row that was held.** Each saved message and call that the device
  held when the steer was sent, or the request answered, stands above it. One saved later goes below.
  It is a row and no count, since older rows can come in afterwards.
- **The stream can move that line down.** A message that streamed above the split and is saved only
  later stays above it, and takes the saved text with it.
- **A message being written of which nothing is held stands above too.** Its text was all lost, so
  it does not show yet. Its row comes after the split, and belongs above it: it began before.
- **A receipt keeps that place when the turn ends.** No stored row stands for it, so the device
  places it again by the same rule: after what was stored when the request was answered, and what
  had streamed by then. The streamed text alone is not enough: in a turn taken up midway, or with a
  gap, it is only the end of what was on screen, and the receipt would go above all the rest.
- **A subagent started after the split stays below it.** It has no message in front of it, so its
  stored row comes straight after what stood above, and "stored then" must not take it along. A call
  that was heard below the split stays there: while the turn runs, when the rows are read again, and
  when it ends.
- **A call that was not heard goes where the running view read it.** In a turn that reads its rows
  it is above the split, also if it was made after it: a row does not say when. In any other turn the
  running view placed it by the messages, and the receipt stays above it.

Limits. For a steer they last while the turn runs, and its stored row gives its place when the turn
ends. A receipt has no row, so where it is placed above a message, it stays there.

- A message that began before the split, of which no delta was heard at all, shows below it.
- The gateway stores a redirect that ends a reply as a plain user row, and the rows of the turn are
  read only up to it. A device that was not there does not show a message from after it until it
  hears it or the turn ends.
