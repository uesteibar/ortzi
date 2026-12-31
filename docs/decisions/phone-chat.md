# Decisions · phone-chat

The chat of the phone takes the look of mock round 4. No behaviour changes. `docs/design.md` has the rules; here is why.

- **Each field of a request is a white box of its own under the sheet, as on the Mac** (`mac-chat.md`, "A request"). The sheet holds what the bot shows, the box what he gives. A card with nothing to show has only the box. The round send button is in the box, and Skip stands on the tray: it answers for the whole card, as Deny does.
- **"Another answer" is such a box, under the choices.** On the Mac the composer takes these words. With several answers, "Send" under the box sends the picked ones and the round button sends the words, as before.
- **The waiting time and "1 of 3" stay, before the sign.** The mock leaves them out; the app had them.
- **The actions of an approval do not scroll with the card.** The buttons of the other kinds do: they stand under fields and choices that he has to pass first.
- **The microphone is the ink button when it is alone, and has no fill beside Stop.** The composer has one ink button at a time.
- **The composer has no darker edge when it has the focus.** The cursor and the second row say it.
- **No line under the header of a chat and of a new session.** Home and the mock have none.
- **The colours of a selection in his bubble are its own.** The usual ones do not show on ink. The handles are a middle grey, because they stand half on the bubble and half on white.
- **A message on its way is his bubble at 65 %.** White on it stays readable. A refused one is at full strength.
- **Buttons and sheets are one component each** (`Buttons.kt`, `Sheet.kt`). A button shows a press by its fill and by 2 % of its size; with the animations of the system off only the fill changes. The focus of a keyboard shows the same fill.
- **The ring stays for the connection and for a message on its way.** All that a bot does has the sign.
