# Decisions · composer-narrow

The composer's row in a small window of the Mac.

**Decided by the owner on 2026-12-31**

- **One chip, one drop-down.** The model, the effort and the approvals are one chip that opens one
  drop-down, as the phone's one name opens one sheet. It takes the place of the three chips, and of
  a second line for the composer, which he turned down. `docs/design.md`, "Model picker", says how
  it works.

**Where `docs/design.md` leaves it open**

- **The chip's text is cut from its end.** The effort goes before the model's name, so the name
  stays readable in the smallest window while a turn runs. The phone keeps the effort whole.
- **The keys inside the drop-down.** `⇧⌘E` and `⇧⌘A` move to their part when it is open, and close
  it from there. ⇥ goes round inside the drop-down.
- **The drop-down keeps its size,** 340 by 420 px: with nine levels the list of models is what
  becomes shorter.
