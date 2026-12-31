# Decisions · time-per-message

- **One reply item per message of the bot, live and stored.** The first message of a reply keeps the id that the whole reply had (`a:<after>`); the next ones are `a:<after>#1`, `#2`. Both ways count only the messages that say something, so the ids agree.
- **A stored message has the time of its row; a live one the time at which this device first heard it.** The event frames carry no time. The row's time replaces it when the rows arrive.
- **The part of a segment below a steer is dated by when its first text arrived.**
- **Accepted: after a reconnect in a turn, replayed messages have approximate times until the turn ends.** Nothing is asked of the gateway to mend that.
- **Only the text that still grows is streaming.** The last message of an ended turn stays so until its rows arrive, as the reply did before.
- **With fewer segments live than rows** (`display.interim_assistant_messages` off, or a dropped seal), the live item splits when the rows arrive: the first keeps the id, the others are added.
- **"New" stands above the first message that is newer than what he has seen.** When that is not known, it stands above the start of the last reply, not above its last message.
- **The preview of a bot row is the last finished message**, no longer the whole reply.

On the phone, a bot's message has no minimum height. The 48 dp of the drag area
stood under the gap, so a one-line message left a wider space below it than the
other messages. The drag now takes the gap above the message too, which keeps a
one-line message about 40 dp high to catch. 48 dp is for what is tapped.
