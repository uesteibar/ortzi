# Decisions · reading-chat

Days, one-message time drag, Markdown, code copy and text size. The look and behaviour are in `docs/design.md`, "Chat".

## Days

- **The day is worked out in the shell**, from the time of each message and the local time zone. The core has no time zone of the reader.
- **A message without a time gets no day.** A message of his that is still on its way has no time yet, so it stands under "Today".
- **Desktop: the day is a row of its own** in the virtual list. When older messages of its day arrive, it moves up, and the list is corrected after the new rows are measured, so that the line he reads does not move.
- **The phone reads the day again** at local midnight, at least once a minute and when the screen comes back, so that a changed clock or time zone is noticed.
- **The phone has no "New" separator**, so "day first, then New" holds on the desktop only.

## Time drag

- **Only a row that has a time moves.** Grey lines from other bots, receipts and messages on their way have none.
- **A scroll of the list, a code block or a table, and a text selection, take the movement first.**

## Markdown on the phone

- **`commonmark-java`, with its table and strikethrough extensions, reads replies.** It replaces the app's own parser, and with it the line in `android-markdown-links.md` that says Android parses markdown itself. The rules for links there still hold.
- **Raw HTML in a reply shows as text.**
- **Heading sizes are 20, 18 and 16 sp** (level 1, level 2, the rest). The design sets none.

## Tables

- **Desktop: a cell over 18 characters is at least 9 em wide, one over 40 characters 13 em.** Headings stay on one line. A shorter cell may wrap at a space.
- **Phone: a column takes what its words need, and long text wraps at 13 em.** Room that is left goes to the columns that wrap.
- **A table that is written as raw HTML** on the desktop scrolls by itself, without the wrapper of a Markdown table.

## Copy

- **The check shows only once the clipboard has taken the code.** A refused copy changes nothing. The control is named "Copied" while the check shows.
- **Desktop: the sanitizer stays the last step.** The button is part of the sanitized HTML, carries a mark made at each start so that a reply cannot pose as it, and has no handler of its own.

## Text size

- **One style variable, `--chat-text`,** holds the size on the desktop. Code and days are 0.833 of it.
- **The size is kept on the device** (`prefs.ts`), as the pins are.
- **The keys of the size are heard in a field too**, and the app takes them from the browser's zoom.
