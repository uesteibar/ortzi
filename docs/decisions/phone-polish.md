# Decisions · phone-polish

## Capitals

- **Three fields ask for a capital at the start of a sentence:** the composer, "Another answer" on a request card and the rename field. A secret, a password and a code have fields of their own, which ask for none.

## Enter on a hardware keyboard

- **The key is taken before the soft keyboard sees it.** A soft keyboard that is up takes a hardware Enter and writes a new line. An Enter that a soft keyboard sends itself is not taken.
- **While a word is being composed, the press goes to the keyboard**, which finishes the word. The next press sends.
- **One send for each frame.** A second press before the screen is drawn again does nothing: it would act on a composer that still looks full, or stop the turn that the first press started.
- **With nothing to send, or only spaces, Enter does nothing** and adds no line. That holds for a queued message that was emptied in the editor too, although its Save button would remove it.
- **Under the skill list, Enter completes the first row.** A name that is typed whole is sent, as on the Mac. The phone's list has no chosen row and no arrow keys. During a turn a skill or a command waits in the queue, as with the Queue button.

## The column

- **The column is 760 dp, as on the Mac.** The margins of a phone stay around it: 18 dp beside the messages, 12 dp beside the composer.
- **A message of his keeps its share of the column (80%).** The Mac's own limits for a bubble and for a reply are not added.
- **The header and the connection line keep the whole width.**
- **The time swipe starts anywhere across the screen**, level with a message, and the list scrolls beside the column too.

## Ticks

- **Both are the system's clock tick**, through the view, so the system's touch feedback setting decides.
- **The swipe ticks at the distance from which a release archives.** It ticks again only after the finger has gone 12 dp back from there. A quick flick that archives from a shorter distance has passed no point, and does not tick.
