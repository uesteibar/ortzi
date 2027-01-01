# Decisions · steer-keeps-messages

A steer and the receipt of an answered request split a reply. In a turn that was not heard from its
start, the events no longer hold the earlier messages and only the stored rows do. The split
dropped those rows, so what was on screen above it was gone until the turn was stored.

- **A split turn reads its rows like any other.** It needs them under the same two conditions:
  something was missed, and the turn is one-shot or was not heard from its start.
- **The split remembers how many rows there were.** Each saved message and call that the device held
  when the steer was sent, or the request answered, stands above it. One saved later goes below.
- **The stream can move that line down.** A message that streamed above the split and is saved only
  later stays above it, and takes the saved text with it.
- **A message being written of which nothing is held stands above too.** Its text was all lost, so
  it does not show yet. Its row comes after the split, and belongs above it: it began before.

Limits, all of the running turn only. The stored rows give the true order when it ends.

- A message that began before the split, of which no delta was heard at all, shows below it.
- The gateway stores a redirect that ends a reply as a plain user row, and the rows of the turn are
  read only up to it. A device that was not there does not show a message from after it until it
  hears it or the turn ends.
- A turn with more rows than one page has no row of its own prompt in the page. Then no saved
  message can be given to it. This was so before, with or without a steer.
