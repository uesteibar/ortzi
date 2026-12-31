# Ortzi · design

The owner approved this design on 2026-12-29, on mock round 3: "I genuinely love this".

## Source of truth

- **Phone:** `mocks/r3/a/` (`index.html`, `app.css`, `app.js`).
- **Desktop:** `mocks/r3/b/`.
- **Shared:** `mocks/r3/shared/` holds `tokens.css`, `icons.js` (Lucide 1.96.0), `avatars.js` (the faces) and `data.js` (sample content only).
- **See them:** `python3 -m http.server --bind 127.0.0.1 --directory docs/mocks`, then open `/r3/index.html`. The page shows every screen below. A mock picks its layout by width: 700 px or less is the phone.
- **Authority:** this file first, then the round 3 mock. The mock code is a reference for look and behaviour. It is not code to ship.

Screens by hash (add to `a/index.html` or `b/index.html`):
- `#home`, `#home?folded=1` (projects collapsed), `#bot?id=civic` (a bot without sessions)
- `#chat` (a running turn with a steer and a queued message), `#chat?demo=1` (live composer), `#chat?details=1` (steps), `#chat?voice=1`, `#chat?model=1`, `#chat?model=1&mq=son`
- `#approval`, `#question`
- `#new?bot=orbit&project=p_meridian` (draft), `#places` (place picker)
- `#finder`, `#finder?q=saved`
- Phone only: `#home?swipe=1`, `#home?archived=1`, `#push`

## Taste (binding)

- Light theme only. White backgrounds and neutral greys. Never beige, cream, warm grey or pastel.
- Monochrome with a grey accent. One colour, magenta, with one meaning: needs you.
- Minimal and app-like. Hairlines, type and space. No boxes around rows, no cards, no shadow except on popovers and sheets.
- Calm, sparse motion: 120 to 320 ms, ease-out, only for a real state change. No bounce. The working mark is the only loop that stays, small and slow; the sign of a lost connection turns for three seconds at most. With reduced motion, no animation.
- No number or label that does not help a decision.
- Copy: concrete, calm, sentence case, English, no emoji, no filler.
- His references: the Grok bot Mac app (`mocks/r3/refs/grokbot-mac.png`, but light) and `https://openbot.run/`.

## Tokens

Take every value from `mocks/r3/shared/tokens.css`. The main ones:

- Surfaces: `--bg #ffffff`, `--sunk #f6f6f6`, `--sunk2 #eeeeee`, hairlines `--line #e7e7e7` and `--line2 #f0f0f0`.
- Ink: `--ink #141414`, `--ink2 #555555`, `--ink3 #8b8b8b`, `--ink4 #c7c7c7`.
- Selection is ink at low alpha (`--sel`, `--sel2`). A primary button is an ink fill with white text.
- Needs you: `--att #c000b8`. Errors and Deny: `--bad #c43a1f`.
- Radius: 6, 10 (rows, inputs), 14 (cards), 20 (composer, sheets; 26 for the phone's composer).
- Type: Allo variable for everything, system mono for code. Desktop base 14 px, phone base 16 px. Tabular numerals.
- Chat reading type: Allo variable with roundness (`ROND`) at 100 for message text in the transcript (his bubbles, bot replies and opened peer blocks); everything else keeps `ROND` at 30, and code stays mono.
- Roundness (Allo's `ROND` axis): 30 (`--rond`), and 100 (`--rond-chat`) for the text of the messages in the transcript only: his bubbles, the replies and the opened "Message from" block. The owner asked for it, as chat text read hard on the eye.
- Icons: Lucide only. 16 px in rows, 18 px in bars.

## Marks and faces

- One mark per row, the strongest of: **needs you** (magenta dot), **working** (a small, slow, neutral animated mark), **unread** (solid ink dot). Idle shows nothing.
- A **face** is a shape, a colour and eyes, with no tile or ring. Each bot has a fixed face. The faces are the only other colour in the app. `avatars.js` is a static port of the Hermes bot faces (MIT).
- Face sizes: 48 px in a phone bot row, 44 px in the rail and in a desktop bot row, 24 to 28 px in headers, 20 to 24 px in small rows.

## The bot row

- Tall, two lines. Phone: 72 px. Desktop list mode: 64 px.
- Line 1: the name (weight 500) and the time at the right in grey.
- Line 2: one line of the last message of the bot chat in grey, then the mark of the bot chat.
- Unread: the name and the preview go to ink. Needs you: the preview is the request title in ink. No magenta text.
- Selected: a soft rounded fill. No border.
- These marks show the bot chat only (product rule 1).

## Needs you

- Phone: a section pinned at the top of home. Desktop: one round button with the count at the top of the rail, which opens a small panel.
- Each row: what is asked, where, and how long it waits. It opens the conversation with the request card visible.
- With nothing waiting, the section or button does not exist.

## Pinned and archived sessions

- A session row offers "Pin to top" or "Unpin": on the phone in the row sheet, on the Mac in the right-click menu of the row, in the menu of the title over the chat, and with the key P on a focused row. A bot chat offers neither.
- The pin is Hermes' own flag, so both devices show the same pins, and Hermes leaves a pinned session out of automatic archive. A pinned session stays in its project, with a small grey pin.
- **"Pinned"** is a section over the bots: on the phone between "Needs you" and the bots, on the Mac at the top of list mode (the rail has a button, below). A row shows the bot's face, the title and the mark, and takes the actions of a session row. Without a pin there is no section.
- **On the Mac rail** a pin button stands under the "Needs you" button, in its place when nothing needs you. It carries no count and no mark. It opens a panel headed "Pinned", built like the "Needs you" panel: face, title, state mark, time. A press opens the conversation and closes the panel; so do Esc and a press outside, without opening anything. One rail panel is open at a time. A focused row takes the menu and the keys of a session row. The sessions column has no "Pinned" section.
- An archived session opens from the finder. In the place of the composer stand one quiet grey line, "Archived", and a "Restore" button.

## Phone: the tree

- Home is one list: Needs you, Pinned, then the bots.
- A tap on a bot row opens its bot chat. A 48 px target at the right opens the bot in place.
- **Inside an open bot** stands only what matters now: a grey "New session" row, then its recent sessions by project, then "See all". Their text starts under the bot's name (76 dp).
  - The sessions: every one that needs him, works or is unread, and of the others the latest five of the last 24 hours, for the whole bot. A pinned session gets no place for its pin.
  - The groups: the project of the strongest session first (started here, needs you, working, unread, then the latest activity), and the same order inside a group. Sessions with no project are the group "No project". A project with nothing to show has no group.
  - A group header is the project's name and a 48 dp "+" ("No project" has none). It does not collapse, and has no count and no chevron.
  - "See all" shows the number of sessions in grey and a chevron at the right. With only empty projects it has no number. A bot with no project and no session has no "See all".
- The row of the open bot sticks to the top while its sessions scroll.
- A session row on the home shows the title and its mark. It shows no time.
- **"See all"** is a screen with every project of the bot and all its sessions:
  - The top bar is that of a chat: the Up arrow, the face, the bot's name over "All sessions", and "+". Under it stands a sunk field, "Filter sessions", which does not take the focus by itself.
  - The projects with sessions come first, in the core's order, then the empty ones. A header has the chevron, the name, the count, the mark when it is collapsed, and the 48 dp "+". It sticks while its sessions scroll, and the phone remembers what is collapsed.
  - A row is that of the home, with the time at the right when it has no mark.
  - The filter matches titles and project names, as on the Mac, also in a collapsed project. With no match: "No session matches “x”."
- A collapsed bot with work in its sessions shows one quiet line for it, only when there is something to say.
- Every row and target is at least 48 px high.
- A conversation takes the whole screen: a top bar with the Up arrow, the face, the title and "+". The Up arrow and system Back return to the chat he came from, else to the list he opened it from: "See all" as he left it, with its place and its filter, or home at its place.
- It must read as Android: no bottom tab bar, no "‹ Back" text button.
- **Rename a session:** a long press on a session row offers "Rename" alongside "Archive" in the row sheet, opening a plain monochrome dialog with the title selected, "Cancel" and "Rename" (never offered on a bot chat; a refused rename shows the reason in the snackbar and keeps the old title).
- **Empty projects** show in "See all" and in the new-session place picker, not under an open bot.
- **Pinned bots:** bots draw in the order given by the core (pinned first, then latest activity); a long press on a bot row offers "Pin to top" / "Unpin" in the row sheet (kept on the device in pinned order and sent via `setPinnedBots`), and pinned bots show a small grey pin glyph next to their name.

## Desktop: the rail, then the sessions

- **The rail** (72 px): one face per bot in a 56 px target. The selected bot has a soft rounded fill.
  - Top right of a face: the mark of the bot chat, with a 2 px white ring.
  - Bottom right, smaller and quieter: the mark of the sessions. Grey when sessions work or have unread replies, magenta when a session needs him. The two marks never merge.
  - Hover or keyboard focus on another bot shows a card: name, time, the preview, and one line such as "Sessions · 1 needs you · 2 working". The selected bot shows no card.
  - The rail also holds the Needs-you button, the Pinned button, the finder button and "+".
- **List mode** (248 px): the same column as bot rows. A button and ⌘B switch the modes. The rail is the default, and the choice is remembered.
- **The sessions column** (280 px): the bot's face and name, a "+", a pinned two-line "Bot chat" row, a filter field, then every project with its sessions, active first, with sticky project headers.
- **The Mac window has no title bar.** The window buttons sit over the top of the bots column, which starts below them (in full screen they are hidden and the space closes); every column runs to the top edge, and its top strip drags the window and zooms it on a double click, with controls still taking their presses. Other systems and the browser keep their frame.
- ⌘. closes and opens the sessions column. When it is closed, a breadcrumb in the chat header ("Orbit › Meridian › MER-378") shows the place and opens it again. The choice is kept per bot.
- **A bot without sessions has no sessions column.** The chat takes the room, and its header has a "New session" button with a text label. When the first session starts, the column comes in.
- **An empty project** shows like any other: its header (count 0) with no rows under it, so that "+" can start its first session. A bot with only empty projects has a sessions column. The filter keeps an empty project only when it names it.
- **Pinned bots:** a right click on a bot row or face offers "Pin to top" or "Unpin", in the same menu as a session row. Pinned bots come first, in the order in which he pinned them, the others by latest activity. A small grey pin stands next to a pinned name (in the rail, on its hover card). The pins are kept on the device.
- Widths: the chat starts at 352 px with the column, at 72 px without it, and at 528 px in list mode.
- The column opens and closes in 220 ms. The text column of the chat stays centred in the room that is left.
- **Rename a session:** a right click on its row opens a small menu (white, hairline border, 13 px) with "Rename" and "Archive"; a right click on the title over the chat offers "Rename". The title becomes a text field in place, selected: Enter saves, Esc cancels, leaving the field saves. A bot chat has no name of its own, so it offers neither.

## Chat

- His messages: a sunk rounded bubble at the right. The bot's replies: plain text on white at the left, in a column of about 760 px at most.
- A steer looks like his message with a small steer mark.
- Times are hidden until hover (desktop) or a drag to the left (phone). On the phone, a drag to the left moves only the message under the finger (capped at 64 dp with resistance), uncovers its own time at the right edge and slides back in 200 ms on release; tapping a message shows no time, and TalkBack exposes each message's time without dragging.
- Each message that the bot says is its own message with its own time, also when several make one reply: they stand with the gap between messages, not between paragraphs. "Replied to <bot>" stands over the first of them only.
- **Days:** above the first message of each day stands the day, centred in quiet grey, with no pill and no lines: "Today", "Yesterday", the weekday (2 to 6 days ago), else "14 December", with the year when it is not this year. Days are calendar days in the local time zone, and the words change as midnight passes. The first loaded message always has its day; when older messages of that day arrive, it moves up to them and what he reads stays where it is. Where the "New" separator falls on the same message, the day comes first. There is no floating date.
- **Links** show their words, underlined. Only `http` and `https` addresses open; for any other address the words stay.
- **Tables:** hairlines between rows, no outer box, columns aligned as written. No word is cut, long text keeps a readable width, and a table that does not fit scrolls sideways inside itself. On the phone a soft fade stands at its right edge while there is more.
- **Code blocks:** a "Copy code" control at the top right copies the code alone, without the fence or a last line break, and shows a check for 1.5 s once the clipboard has taken it. Desktop: it shows on hover and on keyboard focus. Phone: it is always there, with a 48 dp target. The end of a long line can be scrolled clear of it.
- **Size of the text.** Desktop: ⌘+ (or ⌘=), ⌘− and ⌘0 step the messages, code, tables, days, the "New" separator and the composer's field through 13, 14, 15, 16, 17, 19, 21 and 24 px; 15 is the usual size. The lists, bars and menus keep their size. The size is kept on the device, and he keeps his place: at the end he stays at the end, else the same message stays in view. Phone: the text follows the font size of Android; there is no setting of its own.
- **Messages between bots:** what another bot says to this one is one quiet grey line, centred, "Message from <bot>" with a small chevron, closed until a press opens the message as markdown in a sunk block under it; it is never a bubble of his. A reply to another bot has a quiet grey line above it, "Replied to <bot>", and shows whole.
- **The status line** sits at the tail while a turn runs: the working mark, what the bot does now in plain words, and the elapsed time. It replaces itself and never stacks. The line is plain: it is not a button and it opens nothing (decided by the owner on 2026-12-29).
- **Steer:** a message sent while the turn runs closes the current reply where it is and shows after it. All later text goes into a new reply below.
- **Queue:** a queued message sits in a tray directly above the composer, with edit and remove. It enters the transcript when its turn starts.
- **Running tasks** (desktop): while processes or subagents run behind a conversation, one quiet grey control stands at the right end of the chat header: the working mark, "1 task running" or "N tasks running", and a chevron (it moved there from the composer's top edge, decided by the owner on 2026-12-30). A press opens a popover under it, at the right, with one row per task (a terminal or agent glyph, the title on one line, the time since it started); a second press, or a press outside, closes it. It is closed by default and goes with the last task, an open list with it. A long title gives way to the control, also in a narrow window, and the control takes its press although the header drags the window.
  - A task that the gateway can stop has a quiet grey "Stop" on its row, "Stopping…" and off while the order is out; a refusal shows its reason on the row. In the open list ↑ ↓ move, `X` stops the focused row, Esc closes, and Tab out of it closes it.
  - A press on a row shows the whole command of a process, or the whole goal of a sub-agent, and a second press closes it; a quiet chevron after the title says so. The text stands under the row's line in a sunk block (mono for a command, normal type for a goal), wrapped with its line breaks kept, scrolling inside its own box beyond 200 px, and can be selected and copied; a press or a drag in the block leaves it open. Where only the start is known, one quiet grey line says "The gateway sent only the start". Rows open on their own and all start closed. An opened text scrolls into view, without moving what is already visible; a row taller than the list starts at its line. The list scrolls within itself, up to 420 px and half the window. Enter and Space open and close the focused row.
- **Selecting text** (desktop): the text of every message, code block, receipt and opened "Message from" block can be selected and copied, also across messages. Controls and the times that show on hover are not selectable.
- **Composer:** text field, attach, microphone, send. On the desktop also two quiet chips for the model and its effort such as "Opus 5.6" and "High" (see "Model picker") and a third for the approvals (see "Approvals"). The focused composer on the desktop has an ink border and no ring outside it. On the phone the microphone and send share one place (the microphone when the composer is empty, send when it has text), decided by the owner on 2026-12-29.
  - On the phone one name opens everything, decided by the owner on 2026-12-31. At rest the composer is one row: paperclip, the field, the microphone, and Stop while a turn runs. It opens to two rows when the field has the focus, holds text or files, a queued message is being edited, or the sheet is open: the text above, and under it one row, never a second, at any width: paperclip, the name, the buttons. It opens and closes in 200 ms without a bounce, and at once with reduced motion.
  - The name is one quiet control, 48 dp high: "Opus 5.6" and, in lighter grey, "High", with no chevron. A model with no effort setting shows its name alone. A name that does not fit is cut with an ellipsis and the effort stays whole. While approvals are Off a crossed shield stands before the name, and at rest as a 48 dp button before the microphone; Ask, Manual and Smart show no mark. The name and the shield open the sheet. TalkBack reads "Model Opus 5.6, effort High, approvals Ask".
  - Steer is the round arrow, like Send, and TalkBack says "Send as a steer"; "Queue" stays a word beside it. While a queued message is edited: "Cancel" as a word and a round check, "Save queued message" to TalkBack.
  - The grey lines (a refused choice, a fallback, "Use it", a file error) stand above the text, also at rest.
  - While a turn runs, Enter sends a steer. Queue is a visible second choice. With an empty composer, the send button is Stop.
  - Stop ends the turn, removes the status line and holds the queue ("Queue held", with Resume).
- **Voice note:** a recording state with a timer, a live waveform, discard and send. The waveform follows the sound: soft and loud speech differ in height, and silence is a row of low, still dots. Monochrome. On send the composer is free at once, and until the message is there the note stands at the end of the transcript as its bubble, dimmed, with "Transcribing…" (or, when it is refused, with the reason, "Try again" and "Discard").
- **Attached files** (desktop):
  - Added by the paperclip (several at once), by a drop on the chat pane, which shows one quiet line across it, "Drop to attach", and by a paste into the composer (a pasted picture is "Pasted image" with the time; pasted text stays text).
  - They stand inside the composer above the text field, in one row that scrolls sideways: a picture as a small thumbnail, another file as an icon with its name and size. Each has a remove control, and Backspace in an empty field removes the last one. They belong to the conversation or draft, as the typed text does.
  - Send works with files and no text. With files there is no microphone. During a turn files are not a steer: they are queued, and the composer says so. A file over 64 MB is refused at once, in one quiet line in the composer.
  - In the transcript a message of his shows its files above its text: a picture as a picture, 320 px wide at most, rounded as the bubbles, in its own proportions; another file as a chip with an icon, its name on one line and its size. A press does nothing yet. Until the message is there it waits as a voice note does.
- **Attached files:** the paperclip opens the system file picker for multiple files of any kind, and other apps can share files to Ortzi (Home shows one quiet top bar, "N files to send: choose a chat" with "Discard", attaching them to the next opened chat or draft). Attached files sit inside the composer above the text field in a horizontally scrolling strip—rounded thumbnails for pictures and monochrome chips with icon, name and size for other files, each with a 48 dp remove target—owned by that conversation or draft; Send is active with files and no text, the microphone is hidden while files are attached, files over 64 MiB are refused immediately via metadata ("<name> is larger than 64 MB") without reading bytes, and sending reuses the dimmed pending/refusal row mechanism ("Sending…", or reason with "Try again" and "Discard"). In the transcript, his files render above his bubble text: pictures at most 240 dp wide with bubble-matched corners and real proportions (or a chip with the name when `image` is null), and other files as monochrome chips with icon, single-line name and size.
- **Messages between bots:** a message from another bot renders as a centred quiet grey line ("Message from <bot>") with a small chevron, closed by default, opening in place as markdown in a sunk rounded block (never a user bubble); a reply to another bot shows one quiet grey line ("Replied to <bot>") above the full reply.
- **Running tasks:** when background tasks run, the working mark and their count stand before "+" in the chat header (a 48 dp target, TalkBack "1 task running" or "N tasks running"); nothing sits on the composer's top edge. A tap opens a bottom sheet with that title and one row per task (process/subagent glyph, single-line ellipsised title, elapsed time). The count and an open sheet go with the last task. A row with `canStop` adds a quiet grey "Stop" text control (48 dp touch height, no red or magenta, TalkBack "Stop <title>"), which shows "Stopping…" while pending and displays any refusal reason on the row; a row without `canStop` has no control. A tap on a row (48 dp) shows the whole command of a process, or the whole goal of a sub-agent, under its line, and a second tap closes it (TalkBack "Show full command" / "Hide full command", "goal" for a sub-agent); a quiet chevron after the title says so. The block is sunk grey on the white sheet, mono for a command, scrolls beyond 240 dp, and a long press in it selects text; "The gateway sent only the start" stands under a text that is not whole. An opened text scrolls into view in the same way. The list scrolls within the sheet.
- **Selectable chat text:** long-pressing text in a user bubble, bot reply, code block or opened peer block starts native system text selection with handles and Copy within that message, while taps on links, timestamps, voice bubbles and peer toggles keep their actions.

## Requests

- **Approval:** a card docked directly above the composer, so it cannot scroll away. It shows the title, the full command in mono and the one-line reason. Actions in this order: Deny (quiet), Always in this session (secondary), Allow once (primary). On desktop ⌘↵ allows once. Only what the gateway takes is offered. The title says what it is for: a command, the edit of a file (its path and the changed lines), or a scheduled job.
- **Question:** the same dock, with the question, the choices as buttons and a text field for another answer. On desktop that field is the composer below. The text of a choice wraps and is never cut. Short choices stand side by side.
- **More than one answer:** each choice is a row with a checkbox, and Send (primary) answers with those that are picked.
- **Questions that belong together** come one at a time, with their place before the time ("1 of 3").
- **A key, the sudo password, a master password, a one-time code:** what it is for in mono, one masked field with a round send button, and Skip (quiet). A key also says "Saved on the gateway. The bot does not see it."
- **A login to save:** the site in mono, a field for the name, a masked field for the password, Save login (primary) and Skip.
- **Anything else:** "<bot> is waiting for you" and "Ortzi cannot show this request. Answer it in the official app." It has no actions.
- A tall card scrolls inside itself and leaves the composer in sight.
- Magenta marks the card with an edge or a mark. It never fills the card.
- After an answer, the card becomes a one-line receipt in the transcript, such as "Allowed once · 23:41". What he typed into a masked field is never in it: "Key sent", "Password sent", "Code sent", "Login sent" or "Skipped".

## New session

A new session is a **draft**: an empty chat for one place, with the cursor in the composer. The first message creates the session. No dialog and nothing to confirm.

- The draft: the face, the title "New session", one big sentence in the middle of the pane, one grey line under it ("The session starts with your first message."), and the composer.
- The sentence is "Start a session with **Orbit** in **Meridian**." The two dark words are the selectors, the bot with its face and then a project of that bot; the other words are grey. With no project it reads "… in **no project**."
- A press on a selector word opens a menu under that word: the bots in the roster's order, or every project of the chosen bot, also the empty ones, with "No project" last. The chosen row is marked.
- A change of bot keeps the project when the new bot has one of that name, else it is no project. Typed text, attached files and a voice note go to the new place.
- Keys: Tab reaches the two words, Enter or Space opens, arrows and Enter choose, Esc closes the menu first and leaves the draft second. A letter typed with no menu open goes to the composer.
- After the first message, the conversation shows with his bubble and the status line. The session is first in its project and works. Back or Esc does not return to the empty draft.
- On the phone the sentence is large (about 26 sp), each selector word has a quiet underline and a chevron, and a tap on it opens a bottom sheet in place of a menu: "Bots" in the roster's order with a quiet count of projects, or "Projects of <bot>" with every project, also the empty ones, and "No project" last.
- Leaving an empty draft: Esc on desktop, Back on the phone. Typed text and attached files stay for that place during the visit, and survive changing bot or project.

Entry points on the phone:
- The "New session" row inside an open bot: that bot, no project.
- "+" at the right of a project header, on the home and in "See all": that project.
- "+" in the top bar of "See all": that bot, no project.
- "+" in the top bar of a conversation: the same bot and project.
- "+" in the top bar of home: opens the draft directly on the most recent place.
- A long press on a bot row: "New session" in the sheet.

Entry points on desktop:
- "+" in the header of the sessions column: this bot, no project.
- "+" at the right of a project header, on hover and on keyboard focus: that project.
- The "New session" button of a bot without sessions: that bot.
- ⌘N: the place of the open conversation.
- "+" in the rail, and ⇧⌘N: the place picker.
- The finder: a group "New session" for a query that matches a place.
- Each tooltip names the place: "New session in Orbit › Meridian".

**The place picker** (desktop) is one flat list with one pick: a search field, the three recent places, then every place. A row is a small face and "Orbit › Meridian"; a bot without a project shows "No project" in grey. On desktop it is the finder in a mode that shows only places.

## Model picker

On the desktop, in place of the picker of mock round 3, the composer of a chat and of a new-session draft has two quiet chips, each with its own popover (the owner chose two, as on the phone, on 2026-12-30): the model, "Opus 5.6", and next to it the effort, "High". A popover grows from its chip in 140 ms, one at a time, and a press outside it only closes it.

**The model chip** (`⇧⌘M` or a press) opens a popover of 340 by 420 px:

- A search field at the top, "Search models". It has the focus.
- The models that he keeps, in groups by provider: a check on the one in use, the name, and at the right in grey the effort that the model remembers.
- In a new-session draft the row of the model in use shows the draft's level.
- A foot: "Edit list", and the keys.
- A press on a model uses it and closes. Keys: ↑ ↓ move, ↵ uses the row, Esc closes and sends nothing.
- Search reaches every model, to use one once without keeping it; a match shows its provider at the right. No match: "No model matches.".
- "Edit list" turns the popover into all the models, each with a checkbox; search filters it; "Done" or Esc goes back.

**The effort chip** always says the level in use for the model in use, so it changes with the model: to the level that the model remembers, else, in a chat, the chat's own or the nearest that the model has, and in a draft the one the model starts with. A model with no levels has no effort chip, and the model chip stands alone. `⇧⌘E` or a press opens a small popover from the chip:

- One quiet title line, "Effort · Opus 5.6", then one row for each level that the model really has, in the gateway's order, "X-high" for extra high, with a check on the one in use. No search.
- It opens with the level in use marked. ↑ ↓ move, ↵ or a press takes the level and closes, Esc or Tab closes. No letter is a command while it is open.

When the gateway refuses a model or a level, the chip keeps the old value and one grey line under the composer says why, with the gateway's reason, until his next choice or message in that conversation.

**A guarded model and a fallback** (both shells, in the place of that grey line; no dialog and no colour). "The chips" here are the name on the phone:

- When the gateway asks before it takes a model (a high price, terms on the data), the chips keep the old value, and the line is the gateway's own sentence with one quiet text button, "Use it" (Enter on the focused button; on the phone a 48 dp target). A long sentence scrolls. It goes with his yes, his next choice, or a message.
- When the last turn ran on another model than the one he chose, the chips show the model that ran and the line says so, with the gateway's reason when it is known: "GPT-6.2 Sol could not respond (authentication failed). Opus 5.6 answered." It goes when the chosen model answers again, or with a new choice.

On the phone these lines take the place of the ones above. One name in the composer opens one bottom sheet for the model, the effort and the approvals, decided by the owner on 2026-12-31 (see "Composer" for the name). The sheet stays open while he changes things; a drag down, Back or a tap outside closes it. A long sheet scrolls inside itself. From the top:

- **Model:** the first three models that he keeps, in the core's order, plus the one in use when it is not among them, with a check on the one in use; then "All models" with a chevron. A tap on a model uses it, and the effort under it follows.
- **Effort:** the label at the left, the level in use at the right, and a slider with one stop for each level that the model really has, in the gateway's order, "X-high" for extra high. The level shown follows the finger; the change is sent once, when the finger lifts, and only if the level changed. A refused level puts the slider back. A model with no levels has no effort section; with one level there is no slider. TalkBack reads "Effort, High" and changes it by steps.
- **Approvals:** see "Approvals".
- The level in use after a change of model is the one that the model remembers; else a chat keeps its own level, or the nearest that the model has, and a draft takes the one that the model starts with.
- A refused choice and the question before a guarded model also stand in the sheet, as it covers the composer's lines.

"All models" opens the model sheet; a pick there, or Back, returns to the sheet above.
- It takes about 70 % of the screen. The header row is the search field, without the focus, and the quiet text button "Edit list".
- Empty query: the models that he keeps, in groups by provider as the core gives them: a check at the left of the one in use, the name, and at the right in grey the effort that the model remembers, or nothing. In a new-session draft the row of the model in use shows the draft's level, as the effort chip does. An empty list is one line, "No model is on your list."
- With a query: every model, also one that he does not keep, each with its provider.
- "Edit list": every model with a checkbox, the search field filters, "Done" goes back.
- A tap on a model uses it and goes back to the sheet above.
- When the gateway refuses a model or a level, the old value stays and one quiet grey line says why, in the sheets and above the composer's text field (two lines there at most). A choice that the gateway did not take is said with its reason until his next choice or message; any other refusal goes after five seconds.

## Approvals

Whether a chat asks before a risky action, chosen in the composer (decided by the owner on 2026-12-30). On the desktop a third chip after the effort: a shield and the choice in use, crossed for Off. On the phone a section of the composer's sheet (decided by the owner on 2026-12-31), and a crossed shield in the composer only for Off (see "Composer"). White and grey only: Off is not magenta and not red.

| Where | Title | Rows |
| --- | --- | --- |
| Bot chat (sets the bot's mode) | "Approvals · every chat of <bot>" | Manual, "Ask before every risky action". Smart, "Judge each action, ask when in doubt". Off, "Run without asking". |
| Session and its draft (sets this chat's switch) | "Approvals · this chat" | Ask, "As <bot> is set: Smart". Off, "Run without asking, in this chat only". |

- A new session starts on Ask. When the bot is set to Off, its sessions show Off, and the Ask row is disabled and says "<bot> is set to Off. Change it in its bot chat."
- On the desktop a press or `⇧⌘A` opens a popover with the keys of the effort one. On the phone the section is the title, a control with two or three parts, and one line under it for the part in use; when a part is disabled the line says why instead. A tap takes the choice and leaves the sheet open.
- There is no chip or control until the value is read from the gateway: a wrong "Ask" is the worst fault. Until then the phone's sheet says "Approvals" and "Not read yet".
- In a bot chat whose own switch is on, the choice in use is Off, and a pick of any mode turns that switch off.
- A change that the gateway refuses leaves the old value, and the grey line of the composer says why.
- The switch of a new session is set before its first message. If it cannot be set, the message still goes, and the line says so.

## Projects collapse

- A project header is a chevron, the name and the count. The whole header toggles. The "+" is its own target.
- A collapsed project keeps its count and shows one mark for what is inside: needs you, then working, then unread.
- The choice is remembered per project. Default: open.
- A session opened from the finder, a push or Needs you opens its project.
- Desktop keys on a header: ← collapses, → opens, Enter and Space toggle.
- The height changes in about 180 ms.

## Archive and read state

- Only an idle session can be archived. A working session, a session that needs him and a bot chat cannot.
- **Phone, swipe left on an idle session:** the row follows the finger. Past 40 % of the row width, or with a fast flick, the background turns ink and a release archives. Below that, the row returns.
  - After the archive, the list closes the gap, the count changes, and a snackbar shows "Archived", the title and Undo for 5 seconds.
  - A refused swipe: the row gives at most 56 px and shows only an icon, then returns. The snackbar says why ("Working. Stop it first"), without Undo.
- **Phone, swipe right:** mark unread or read. A bot row accepts this too.
- **Phone, safety:** a touch that starts less than 24 px from a screen edge is ignored, because that is the system back gesture. A swipe starts only after 10 px of clearly horizontal movement, so the list still scrolls.
- A swipe is never the only way: a long press opens a sheet with Open, Mark unread and Archive.
- **Desktop:** on hover or keyboard focus of an idle session row, the time gives its place to an Archive button. `E` archives the focused row. A toast shows "Archived", the title and Undo for 5 seconds. ⌘Z also undoes it.

## The connection

Decided by the owner on 2026-12-30: a small sign at once, and the strip after three seconds only if there is still no connection.

- **The sign** shows from the moment of a loss, and from the moment that he comes back to an app without a connection. It is gone when the gateway answers or when the strip comes. A grey ring of 11 px that turns in 0.9 s, with a fade of 180 ms. Nothing on the screen moves for it. Read aloud it is "Connecting".
- **It must not read as a bot at work.** So it never stands beside a bot's name or face: it stands beside the app's own name, and where that name is not in sight it says its word, "Connecting…", in small grey type.
  - Phone, Home: beside the title "Ortzi". A chat: at the right end of the second line of the header, over the end of a long path and never over the title. "See all": the same place, on the line "All sessions". A new session, a chat that loads and the search: at the right of the header.
  - Mac: beside the Ortzi mark at the foot of the bots column. While that mark is scrolled out of sight, and in a browser, which has none: with the word at the right end of the title in the chat header, over the end of a long title.
- **Meanwhile everything stays**: the status line and the tasks of a running turn, the composer, every button. What he does waits and goes out when the gateway is back.
- **The strip** comes over the chat, and on the phone over Home too, when there is no connection after three seconds: "Offline" with the reason, or "Connecting…" while the first try goes on. A refused token or password is said at once.
- Each time that he comes back to an app that is offline, the sign has its three seconds again before the strip.

## Updates on the Mac

Only a release build looks for updates: at start, every six hours, and from "Check for updates…" in the app menu. White and grey only: an update is not "needs you".

- **The line:** "Update available · 1.2.3", small grey text at the foot of the bots column, in sight also over a long list. In the rail it is a small grey arrow with the same words on hover.
- **The panel:** a centred panel with the notes of every version after his, newest first, then "Later" and "Update and restart". "Later" hides the line until the next start.
- **Not sent:** when there is typed text, a file, a voice note or a queued message, a grey sentence above the actions says that the restart loses it.
- **Download:** a thin bar and the percent take the place of the actions, and the panel cannot be closed. A failure says why in the panel, and the app stays as it was.
- **"What's new":** the same panel, once at the first start after an update, with the new notes. It is also a row in the finder, with the whole changelog.
- **"Check for updates…"** opens the panel with what came of it, also before a sign-in.

## Updates on the phone

Only a release build checks for updates (at start, every six hours while open, and from "Check for updates" in Settings); a debug build shows none of this except "What's new". White and grey only.

- **The line:** "Update available · 1.2.3", one quiet grey line at the foot of the home list.
- **The sheet:** the notes of every version between installed and target (newest first), a one-line notice before Android's first-time "allow installs from Ortzi" prompt, and "Later" (hides the line until the next start) with "Update".
- **Download and install:** downloads the APK into app cache with progress in the sheet, then hands it to the system installer through `FileProvider`; a failed download says why and leaves the app as it was.
- **"What's new":** shown once at the first start after a version change with the new version's notes, and available in Settings showing the whole bundled changelog.
- **"Last recording":** in a debug build only, one quiet grey line in Settings under the version: the recorder that ran, how many level samples it took, the lowest and highest raw peak, and how many samples reached the screen.

## Finder

- Desktop: ⌘K opens a centred panel of about 640 px. Phone: the search icon in the top bar opens a full-screen search.
- Empty query: "Recent", the five sessions that were active last over all bots, then "Bot chats". With a query: matches, then "New session" for a matching place (at most three rows), then a dimmed "More" group with archived sessions and the reason on each row.
- Matches: title matches at the start of a word, then mid-word ones, then those in the place or preview; within each, the latest active first.
- Each row: mark, title, path, time. ↑ ↓ and ⌃N ⌃P move, ↵ opens, Esc closes.
- **Commands** (desktop): what the app can do now is a group "Commands" above the other groups, each with its keys at the right; ↵ runs it where he was when he opened the finder. The core decides what matches and in what order. With an empty query the group stands at the end and holds only "Keyboard shortcuts" and "What's new".

## Push on the phone

- An approval or a question: a notification with what is asked and where. A tap opens the conversation with the card docked.
- A reply in a bot chat: a notification with the bot and the start of the reply. A tap opens the bot chat.
- The mock (`#push`) also shows the actions Deny and Allow once on the approval, and Reply on the bot chat. These actions are a stretch goal (`plan.md`, increment 7). Push is built after the review of the proof of concept.

## Keyboard

Desktop. Everything can be done without the mouse. The owner approved the map; it lives in one list in the code (`desktop/ui/src/ui/keymap.ts`), and the help sheet, the key caps and the finder's commands come from that list.

- **Two kinds of keys.** A single letter acts on what has the focus, and never fires in a text field, a menu search or anything else that is written in. A key with ⌘ (or Ctrl) works everywhere.
- **Esc** does one thing per press. An open layer takes it first (the finder, the help sheet, a menu, a popover, a dialog, the running tasks, a title being renamed, a filter with text in it, the edit of a queued message). Then, if a turn of the open chat runs, Esc stops it, also from the composer, which keeps its focus and text. With no turn it leaves a field first, or leaves an empty draft. A held Esc stops nothing. During a voice recording or an input method composition it stops nothing.
- **One thing has the focus at a time, and it always shows:** a dark 2 px ink ring. The composer shows it with an ink border.
- **A focused row shows at most three key caps**, at its right end, in place of its time where it has one. They are the most used for that kind of row: a session ↵ E R (no E where it cannot be archived), a project header ↵ C, a bot ↵ P, the bot chat ↵ U. Every other key of the row still works and is in the help sheet. The rail has no room for caps.
- **The help sheet** opens with `?` or ⌘/. It shows the group of where he is first. There is no hint bar.

The browser owns ⌘N, so Alt+N and Alt+Shift+N also start a new session, in place and by choosing.

**Back and forward.** ⌘[ goes back and ⌘] goes forward through the places of this visit: an open conversation or a new session draft. The finder, the help sheet, menus and popovers are not places. A new move after going back drops what was forward. A place that is gone (an archived session, a removed bot) is skipped, and so is a draft that was left empty. A draft that became a session is that session. At either end the keys do nothing. The finder offers Back and Forward when there is somewhere to go. The keys work by the character, so a layout that needs Option to type a bracket works, and by the physical bracket keys where they type nothing that another shortcut uses.

**Tab in the finder** is ↓ and Shift+Tab is ↑, in every mode. Tab never takes the focus out of the finder.

**Size of the text.** ⌘+ (or ⌘=), ⌘− and ⌘0 work everywhere, also in a field. The help sheet lists them and the finder offers them.

**Phone.** Back walks the same history, without forward. Home is the root: going there ends the history, so a chat opened from Home or from search goes back to Home.

## Accepted as built

The owner approved round 3 as a whole. He did not comment on these points one by one. They are cheap to change:

- The phone tree shows no session times. The finder still shows them.
- A new session sorts above the needs-you rows of its project.
- The chat shifts sideways on desktop when he moves between a bot with sessions and a bot without.
- The look of the faces.
- The rule that only an idle session can be archived.

## Not designed yet

The mocks do not cover these. When the build reaches one, propose the smallest design that follows this file, and show it to the owner:

- First run: the gateway address and sign-in. The app icon.
- A send that failed, and a quota error with its reset time.
- Empty states: no bots, a bot chat with no messages.
- Content in messages: images, long output. What the attach button offers.
- A line `::preview{file=…}` in a reply. The gateway may send it, and Ortzi does not render HTML UI.
- How unread state and the recent lists stay equal on two devices.
- A narrow desktop window.
- Android details: notification channels, predictive back, the keyboard over the composer and the sheets.

## Not checked in the mock

- A real phone and a real keyboard. Reduced motion. The ⌘ variants of the keys.
- How the opening and closing of the sessions column feels to the eye.
