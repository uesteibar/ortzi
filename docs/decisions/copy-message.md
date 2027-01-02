# Copy a whole message

One action copies a whole message, on both apps. The owner picked the design: a button beside the time on the Mac, and on the phone only an entry in the long-press menu, so nothing new stands on the phone's screen.

## What is copied

The core's view model already holds a reply as the bot wrote it (`ItemBody::Reply.markdown`): formulas as `$…$` and `$$…$$`, files and pictures by name. Both apps copy that text, and for his message its words (for a voice note, the transcript). A message with no words, such as his files without text, has nothing to copy. A message from another bot and the answer of a command stay as they were.

## Mac

- The button is in `desktop/ui/src/ui/chat/copy.tsx`. It stands with the time, so it follows the time's rules for hover, focus and long messages.
- It takes 30 px beside a reply, so the text column of a narrow window is that much narrower. Its margins keep rows from growing.
- The check shows only after the clipboard takes the text. ⇧⌘C shows it on the last reply's button.
- A reply that is still streaming copies what has arrived.

## Phone

- "First in the menu" cannot be had by adding an entry: Compose puts what an app adds after "Copy" and "Select all". `CopyMessage.kt` wraps the system's menu provider and puts the entry in front of what it is given.
- Compose hands that provider to nobody, so each message asks for it with an empty selection container of no size. One provider for all messages is wrong: the platform provider can keep the first menu's callback and show it for another message.
- Picking "Copy message" ends the selection, as the system's "Copy" does.
- TalkBack gets the action on the parts of a message: text, headings, code, table cells, files, pictures and the voice note.
- A voice note that is not yet sent keeps its transcript as it was, not selectable.
