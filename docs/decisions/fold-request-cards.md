# Decisions · fold-request-cards

A request card can take most of a phone's screen. A press on its title row folds it to that row, so that he reads the chat.

## Core

- **The core holds the fold** (`Conversation.request_folded`, `fold_request`), by chat and by request, so both apps behave the same and it stays when he leaves the chat and comes back.
- **It goes with the card.** Once the card is answered, withdrawn or replaced, the fold is dropped, so the next card and the next question of a set come open.
- **It is not stored.** It lasts while the app runs, also through a reconnect.

## Both apps

- **Every card folds**, also the one that cannot be shown.
- **Ticks and typed words stay across a fold.** Leaving the chat loses them as before, while the fold stays.
- **A folded card takes nothing that he cannot see.** Its body is inert: no key, no focus, no screen reader.
- **A fold does not move the cursor into the composer.** A folded card that asks for a value does not take the cursor by itself. A press that opens it gives its first empty field the cursor, if the composer is empty.
- **A folded question still takes his answer from the composer.**
- **A chat at its end stays there; else what he reads does not move.** A chat that is scrolled up by less than the card's body comes to its end when the card folds, and then counts as at its end: opening the card keeps the end in sight.

## Mac

- **The keys of the card are off while it is folded** (A, ⇧A, ⌘↵, X, 1 to 9, W).
- **A mouse press on the title row leaves the focus where it was.**

## Phone

- **A folded card is 48 dp high**, not the 46 of the demo: every target is at least 48 dp.
- **The title row stands outside the card's scroll**, as on the Mac, so a tall card folds without scrolling up first. A very long title takes at most half of the card's height and scrolls by itself.
- **A fold closes a keyboard that was open for a field of the card** and leaves one that is open for the composer. Opening the card does not open a closed keyboard.
- **The chevron is the app's own icon** (stroke 1.75, the demo's is 2).
