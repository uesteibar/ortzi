# Decisions · composer-narrow

The composer's row in a small window of the Mac.

**Where `docs/design.md` leaves it open**

- **A row that has no room takes a second line.** In the smallest window with the bots as names, the
  chat is 376 px wide, and the controls of a running turn do not fit in one line at any size of the
  model's name. Nothing is hidden: Queue, the microphone and Send or Stop go under the chips, at the
  right, and the composer is one line taller. A chip that still has no room goes down in front of
  them.
- **The model's name gives way first,** down to a chip of 70 px, before the row takes a second line.
- The phone's "never a second row" is a rule of the phone's composer only.
