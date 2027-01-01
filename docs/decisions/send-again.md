# Decisions · send-again

A message that did not go and a turn that failed each say why (`design.md`, "A message that did not go" and "A turn that failed").

## A message that did not go

- **The reason is typed state of his message** (`not_sent`), not the text of a receipt. The words come from the core, so both apps say the same.
- **A retry is the same message.** It goes under the id of the first send with the files that are staged already, so one that the gateway did take runs once. Files are not staged again: other paths would make it another message (`admission_conflict`).
- **Where the gateway holds the id as one that will not run** (a conflict, or an admission that is over with an error), a retry goes under a new id. Without this "Send again" could fail for ever.
- **A steer has no such protection.** A steer whose answer was lost and that is sent again can reach the bot twice.
- **Silence is not a refusal.** When only the answer to a send is lost and the turn began, the message is not marked.
- **A file that the gateway did not take** fails before the message exists there, so the app's own pending row says it, with the same line and controls.
- **Limits** are refused as a file is added, by the core (`files.rs`): a file that is over a limit is not added, and one grey line says why. The phone's composer line for files is grey now, as the Mac's.
- **Phone:** "Edit" does not open the keyboard.

## A turn that failed

- **It is an item of the transcript** (`Failed`), with the reason, the time of the reset and what the provider said. It stands where the reply would be, after "Worked".
- **A stored row with an error gets a line, one without does not.** A stop while Hermes retries stores a row with neither, so stops stay hidden.
- **While the turn is live, "what was said" is what Hermes's error sentence quotes** from the provider. The stored row replaces it with its own text when it is read.
- **"The chat is too long for the model" stores nothing** on the gateway, so that line lasts only while the app holds it. A known gap of Hermes.
- **Mac:** a press that opens the line keeps the end of the chat in view, as the line is often the last thing in it.
- **Phone:** the line is 48 dp high, as the other quiet lines, where the prototype has 40. When it wraps, the chevron stands at the right.

## With the motion moments

- **The "Failed" line comes as the "Worked" line does**, named in `came` by the core, on the demo and on a live gateway. No motion of its own.
- **A "Not sent" that comes while the message lands opens with it** (the Mac; the phone measures its rows at each frame).
- **A message that was on screen when the chat opened does not move when it is sent again**, on both apps: a row moves once.

## Tests

- The list of emulator tests is at its limit, so the two phone rig checks are parts of the queue case, not cases of their own.
