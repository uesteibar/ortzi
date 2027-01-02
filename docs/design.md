# Ortzi · design

The owner approved the screens and the flows on 2026-12-29, on mock round 3: "I genuinely love this". He approved the look, the signs and the components on 2026-12-31, on mock round 4.

## Source of truth

- **The look, the signs and the components:** `mocks/r4/`. `tokens.css` holds every value. "In the app" shows the Mac and the phone on the same content, with buttons that play each change of state; "The system" shows every component.
- **The screens and the flows:** `mocks/r3/`, the phone in `a/`, the desktop in `b/`. `r3/shared/` also holds `icons.js` (Lucide 1.96.0) and the font.
- **See them:** `python3 -m http.server --bind 127.0.0.1 --directory docs/mocks`, then open `/r4/index.html` (add `#rail` for the rail, `#sys` for the components) or `/r3/index.html`. A round 3 mock picks its layout by width: 700 px or less is the phone.
- **Authority:** this file first, then round 4, then round 3. The mock code is a reference for look and behaviour. It is not code to ship.
- **Round 4 shows less than the app has.** What it leaves out stays as this file says: the filter of the sessions column, the hover card of the rail, the pinned bots and sessions, the project headers with their chevron, count and "+", the approvals, the running tasks, the one-row composer of the phone, the "New session" row.

Screens of round 3 by hash (add to `a/index.html` or `b/index.html`):
- `#home`, `#home?folded=1` (projects collapsed), `#bot?id=civic` (a bot without sessions)
- `#chat` (a running turn with a steer and a queued message), `#chat?demo=1` (live composer), `#chat?details=1` (steps), `#chat?voice=1`, `#chat?model=1`, `#chat?model=1&mq=son`
- `#approval`, `#question`
- `#new?bot=orbit&project=p_meridian` (draft), `#places` (place picker)
- `#finder`, `#finder?q=saved`
- Phone only: `#home?swipe=1`, `#home?archived=1`, `#push`

## Taste (binding)

- Light theme only. White backgrounds and neutral greys. Never beige, cream, warm grey or pastel.
- Monochrome with a grey accent. One colour, magenta, with one meaning: needs you.
- Minimal and app-like. Type and space first, hairlines where two areas meet. No boxes around rows. A soft grey tray for what waits for him (a request, "Needs you" on the phone). No shadow except on popovers, sheets and, very faint, the composer.
- Calm, sparse motion: 120 to 320 ms, ease-out, only for a real state change. No bounce. The working sign is the only loop that stays, small and slow; the sign of a lost connection turns for three seconds at most. With reduced motion, no animation.
- No number or label that does not help a decision.
- Copy: concrete, calm, sentence case, English, no emoji, no filler.
- His references: the Grok Bot Mac app, but light (<https://x.ai/news/designing-grok-bot>), and `https://openbot.run/`. What to take from it: the avatar carries the state, and most of the work is taking things away.

## Tokens

Take every value from `mocks/r4/tokens.css`. The main ones:

- Surfaces: `--bg #ffffff`, `--side #f7f7f7` (the bots column of the desktop, the only tinted column), `--sunk #f5f5f5`, `--tray #f3f3f3` (a request), `--sunk2 #ececec`, hairlines `--line #e8e8e8` and `--line2 #efefef`.
- Ink: `--ink #0f0f0f`, `--ink2 #5a5a5a`, `--ink3 #808080`, `--ink4 #bdbdbd`.
- Hover and selection are ink at low alpha (`--hov`, `--sel`). A primary button is an ink fill with white text, a secondary one a grey fill, a quiet one has no fill.
- The signs: needs you `--att #c000b8`, unread `--ink`, working `--work #e2e2e2` with dots in `--work-ink #3a3a3a`. Errors and Deny: `--bad #c43a1f`.
- Radius: 6, 10 (inputs, buttons), 12 to 14 (rows, menus), 22 (a request, sheets), 24 (the composer; 28 on the phone). A pill or a circle for chips, icon buttons and signs.
- Motion: `--out` for everything, `--soft` for the signs. 120 ms for a hover or a press, 200 ms for a change in place, 300 ms for a sign, 320 ms for a row that moves.
- **What opens in place closes in place** (decided by the owner on 2027-01-01): a menu, a popover, the controls drop-down, the "/" list, the Needs you, Pinned and Quota panels and the rail's hover card close in 120 ms to 0.98 toward what opened them, with a fade; a toast or snackbar goes down 6 px in 160 ms. A fold of the transcript (an opened "Message from", a command's answer, a subagent, a step's or a task's text, what the provider said under a failed turn) takes 220 ms, one of the composer (the queue tray and its rows, the attached files, the grey lines) 200 ms. With reduced motion every motion is instant, and nothing that is gone asks for frames.
- Type: Allo variable for everything, system mono for code. Desktop base 14 px, phone base 16 px. Tabular numerals.
- Weights: 480 for a name at rest, 640 for a name that is unread or needs him, 600 for a title, 540 for a button.
- Roundness (Allo's `ROND` axis): 40 (`--rond`), and 100 (`--rond-chat`) for the text of the messages in the transcript only: his bubbles, the replies and the opened "Message from" block. The owner asked for it, as chat text read hard on the eye.
- Icons: Lucide only. 16 px in rows, 18 px in bars.

## Avatars

An avatar is a **sealed picture that comes from Hermes**: a look that Hermes makes (a flat shape, a soft face, drawn paths) or a picture that he uploaded. Ortzi treats them all the same, as if it did not know what is in them.

- Ortzi never draws on an avatar, moves it, recolours it or changes it. It may trim it, cut it, and stand something next to it. A design that needs eyes, a shape or a colour of the bot does not work.
- **Trim:** the empty margin is trimmed once per picture, so that all avatars have one visual size. The box of what is visible (alpha over 16 %) is centred, and its longer side is 95 % of the size of the avatar.
- No tile, no ring, no background. An uploaded picture without transparency has corners of 27.5 % of its size.
- The avatars are the only other colour in the app.
- Sizes: 44 px in a phone bot row, 40 px in the rail, 36 px in a desktop bot row, 30 px in "Needs you" and in the header of a phone chat, 24 px in a desktop header, 20 to 24 px in small rows.

## The signs

Three signs say the state of a conversation. They are one capsule that changes its form, so a change is one movement and never a swap.

| State | Sign | Reads without colour by |
| --- | --- | --- |
| Working | A light capsule with "…", three dots that breathe one after the other, 1.8 s a round. The quietest | its width |
| Unread | An ink dot | its size |
| Needs you | A magenta circle with a white "!" | the "!" |
| Idle | Nothing. The picture is whole | |

**On an avatar** the sign stands in the lower right corner, in a cut with a gap of 2 px:

- The cut is a real hole in the picture, not a ring in the colour of the ground, so its edge is right on every picture and every ground.
- The right edge of the capsule is 3 px outside the avatar and its lower edge 2.5 px. It keeps its right edge, and its width says the state.

| Avatar | Height | Width at work | Unread dot |
| --- | --- | --- | --- |
| 30 px | 13 | 20 | 9 |
| 36 px | 14 | 22 | 10 |
| 40 px | 15 | 24 | 11 |
| 44 px | 16 | 26 | 12 |
| 48 px | 17 | 28 | 13 |

- A chat works while a turn runs, and also while only its subagents run. A background process alone gives no sign.
- An avatar under 30 px, and the avatar in a header, has no sign. The header says who it is; the status line and the request say the state.

**Where there is no avatar** (a session row, a project header, a request, the status line) the same three signs stand alone: 13 px high, 21 px wide at work, a dot of 9 px. They stand at the right end of a row, in place of the time.

- On a selected row the capsule of a bot at work is white.
- One sign per row, the strongest of needs you, working and unread.
- Read aloud: "Working", "Unread", "Needs you".

**The changes.** 300 ms with `--soft`. The colour changes at once, never through a mix of two colours. With reduced motion there is no movement and the dots stand still.

| When | What moves |
| --- | --- |
| A bot starts | The corner opens and the capsule comes out of it |
| The answer comes | The capsule closes to the dot, the name gets bold |
| It needs him | The capsule closes to the circle, the dots meet and become "!" |
| He answers | The circle opens and the "!" parts into three dots |
| He reads it | The dot goes back into the corner, the name gets lighter |
| A bot moves up | The row slides over the others to its new place, 320 ms |

**The number of sessions** is the second, quieter mark of product rule 1. It is a number, so it cannot be confused with a sign, and it never stands in the corner of the sign.

- It says the strongest thing only: how many sessions need him (magenta, with a magenta ring), else three dots when any of them works, also when others are unread, else how many are unread (grey). The number is back when the work ends. Nothing when they are quiet.
- The dots of work have no pill: bare light dots (`--ink4`) that breathe with the rhythm of the working sign (1.8 s, 0.2 s between dots), still when the system's animations are off or with reduced motion. Phone: 3.5 dp, 2.5 dp apart. Mac: 3 px, 2 px apart; on the rail, where the mark sits on the picture, a small white ground (19 by 9 px) stays under them.
- Desktop list: right after the name. Rail: at the top right of the avatar. Phone: in place of the chevron that opens the bot; it gives its place back to the chevron while the bot is open.
- Read aloud it says all of it: "Sessions of Orbit, 1 needs you, 2 working, 1 unread".

## The bot row

- Tall, two lines. Phone: 70 px. Desktop list mode: 58 px.
- Line 1: the name and the time at the right in grey. Line 2: one line of the last message of the bot chat in grey. Nothing else stands at the end of the row.
- Unread: the name gets bold and the preview goes to ink. Needs you: the same, and the preview is the request title. No magenta text.
- Selected: a soft rounded fill. No border.
- The sign shows the bot chat only (product rule 1).
- **After a sign-in** (the Connect screen, also after Disconnect, or its demo) the first bots come in one after the other: 240 ms each, up 6 px with a fade, 40 ms apart, all within 0.6 s; then their signs open with their own 300 ms. A start with the last list shows them still. Mac: list mode and the rail; phone: Home.

## Components

`mocks/r4/index.html#sys` shows each one in every state. A new screen is made from these. A part that is missing is added here first.

| Component | What it is |
| --- | --- |
| Avatar | See "Avatars" and "The signs". One component takes the picture, the size and the state |
| Sign | The same three forms without an avatar |
| Session number | 16 px high, a pill (20 px on the phone); work is bare dots |
| Bot row, rail tile, session row | Rounded fill for hover and selection: 12, 14 and 9 px. A session row is 32 px high on the desktop |
| Button | 32 px high (44 on the phone), radius 10 (13 on the phone): primary (ink), secondary (grey), quiet (no fill). A press makes it 2 % smaller |
| Icon button | A circle of 30 px, 48 px on the phone |
| Chip | 30 px high, a pill, grey text, with a small chevron when it opens a menu |
| Request | A grey tray, radius 22, 12 px inside. The title and the sign on top, a white sheet with the command or the choices, then the buttons |
| Composer | White, radius 24 (28 on the phone), one faint line and the softest shadow. One round ink button for send or stop. On the phone the paperclip stands in a sunk circle, and beside Stop the microphone has no fill |
| His message | An ink bubble with white text at the right, radius 19 |
| Status line | One button, 30 px high (48 dp on the phone): the sign, what the bot does now (a command in mono), the time, a chevron. The steps of the turn open over it |
| Line of a turn that is over | One small grey button, "Worked for 2m 18s · 9 steps" and a chevron. The same steps open over it |
| Menu | White, radius 14, rows of 32 px |
| Toast | An ink pill with white text and one action |
| Name and icon | "Ortzi" in Allo, round, weight 640. The app icon is the owner's: a white cloud with two eyes in a blue sky. The one in the mock is not it |

## Needs you

- Phone: a section pinned at the top of home, a grey tray with one row per request. Desktop: one button at the top of the bots column, with the sign and the count (in list mode also the words "Needs you"), which opens a small panel.
- Each row: the avatar with its sign, what is asked, where, and how long it waits. It opens the conversation with the request card visible.
- With nothing waiting, the section or button does not exist.
- Phone: a row comes and goes in 320 ms. It fades while the rows under it slide.

## Pinned and archived sessions

- A session row offers "Pin to top" or "Unpin": on the phone in the row sheet, on the Mac in the right-click menu of the row, in the menu of the title over the chat, and with the key P on a focused row. A bot chat offers neither.
- The pin is Hermes' own flag, so both devices show the same pins, and Hermes leaves a pinned session out of automatic archive. A pinned session stays in its project, with a small grey pin.
- **"Pinned"** is a section over the bots: on the phone between "Needs you" and the bots, on the Mac at the top of list mode (the rail has a button, below). A row shows the avatar, the title and the sign, and takes the actions of a session row. Without a pin there is no section.
- **On the Mac rail** a pin button stands under the "Needs you" button, in its place when nothing needs you. It carries no count and no sign. It opens a panel headed "Pinned", built like the "Needs you" panel: avatar, title, sign, time. A press opens the conversation and closes the panel; so do Esc and a press outside, without opening anything. One rail panel is open at a time. A focused row takes the menu and the keys of a session row. The sessions column has no "Pinned" section.
- An archived session opens from the finder. In the place of the composer stand one quiet grey line, "Archived", and a "Restore" button.

## Phone: the tree

- Home is one list: Needs you, Pinned, then the bots. Its top bar has the quota meter, Search and "+".
- A tap on a bot row opens its bot chat. A 48 px target at the right opens the bot in place.
- **Inside an open bot** stands only what matters now: its recent sessions by project, then "See all", then a grey "New session" row, always last. A bot with nothing else shows only that row. Their text starts under the bot's name (76 dp).
  - The sessions: every one that needs him, works or is unread, and of the others the latest five of the last 24 hours, for the whole bot. A pinned session gets no place for its pin.
  - The groups: the project of the strongest session first (started here, needs you, working, unread, then the latest activity), and the same order inside a group. Sessions with no project are the group "No project". A project with nothing to show has no group.
  - A group header is the project's name and a 48 dp "+" ("No project" has none). It does not collapse, and has no count and no chevron.
  - "See all" shows only when a session of the bot is not in the rows above, with the number of all its sessions in grey and a chevron at the right. So a bot with only empty projects has none, and an idle pinned session that stands only under "Pinned" keeps it.
- The row of the open bot sticks to the top while its sessions scroll.
- A session row on the home shows the title and its sign. It shows no time.
- **"See all"** is a screen with every project of the bot and all its sessions:
  - The top bar is that of a chat with a "+" at the right: the Up arrow, the avatar, the bot's name over "All sessions", and "+". Under it stands a sunk field, "Filter sessions", which does not take the focus by itself.
  - The projects with sessions come first, in the core's order, then the empty ones. A header has the chevron, the name, the count, the sign when it is collapsed, and the 48 dp "+". It sticks while its sessions scroll, and the phone remembers what is collapsed.
  - A row is that of the home, with the time at the right when it has no sign.
  - The filter matches titles and project names, as on the Mac, also in a collapsed project. With no match: "No session matches “x”."
  - A bot with no project and no session says "No sessions yet." in the place and style of that line.
- A closed bot whose sessions have something to say shows the number of sessions, or the dots of work, in place of the chevron. The target stays the same.
- Every row and target is at least 48 px high.
- A conversation takes the whole screen: a top bar with the Up arrow, the avatar and the title. It has no "+": a new session starts from the home or "See all". The Up arrow and system Back return to the chat he came from, else to the list he opened it from: "See all" as he left it, with its place and its filter, or home at its place.
- It must read as Android: no bottom tab bar, no "‹ Back" text button.
- **Rename a session:** a long press on a session row offers "Rename" alongside "Archive" in the row sheet, opening a plain monochrome dialog with the title selected, "Cancel" and "Rename" (never offered on a bot chat; a refused rename shows the reason in the snackbar and keeps the old title).
- **Empty projects** show in "See all" and in the new-session place picker, not under an open bot.
- **Pinned bots:** bots draw in the order given by the core (pinned first, then latest activity); a long press on a bot row offers "Pin to top" / "Unpin" in the row sheet (kept on the device in pinned order and sent via `setPinnedBots`). That sheet also has "New session" and, after it, "See all sessions", which is always there and opens "See all". Pinned bots show a small grey pin glyph next to their name.

## Desktop: the rail, then the sessions

- **The rail** (80 px): one avatar per bot in a tile of 60 by 56 px. The selected bot has a soft rounded fill.
  - Lower right of the avatar: the sign of the bot chat.
  - Top right of the tile: the number of sessions. The two never merge.
  - Hover or keyboard focus on another bot shows a card: name, time, the preview, and one line such as "Sessions · 1 needs you · 2 working". The selected bot shows no card.
  - The rail also holds the Needs-you button, the Pinned button, the finder button and "+".
  - The foot, in the rail and in list mode, holds the quota meter over the Ortzi mark, and stays in sight over a long list.
- **List mode** (272 px): the same column as bot rows. A button and ⌘B switch the modes. The rail is the default, and the choice is remembered.
- **The sessions column** (252 px, white): the bot's name, a "+", a pinned "Bot chat" row, one line with the sign or the time, a filter field, then every project with its sessions, active first, with sticky project headers.
- **The Mac window has no title bar.** The window buttons sit over the top of the bots column, which starts below them (in full screen they are hidden and the space closes); every column runs to the top edge, and its top strip drags the window and zooms it on a double click, with controls still taking their presses. Other systems and the browser keep their frame.
- ⌘. closes and opens the sessions column. When it is closed, a breadcrumb in the chat header ("Orbit › Meridian › MER-378") shows the place and opens it again. The choice is kept per bot.
- **A bot without sessions has no sessions column.** The chat takes the room, and its header has a "New session" button with a text label. When the first session starts, the column comes in.
- **An empty project** shows like any other: its header (count 0) with no rows under it, so that "+" can start its first session. A bot with only empty projects has a sessions column. The filter keeps an empty project only when it names it.
- **Pinned bots:** a right click on a bot row or avatar offers "Pin to top" or "Unpin", in the same menu as a session row. Pinned bots come first, in the order in which he pinned them, the others by latest activity. A small grey pin stands next to a pinned name (in the rail, on its hover card). The pins are kept on the device.
- Widths: the chat starts at 332 px with the column, at 80 px without it, and at 524 px in list mode.
- The column opens and closes in 220 ms. The text column of the chat stays centred in the room that is left.
- **Rename a session:** a right click on its row opens a small menu (white, hairline border, 13 px) with "Rename" and "Archive"; a right click on the title over the chat offers "Rename". The title becomes a text field in place, selected: Enter saves, Esc cancels, leaving the field saves. A bot chat has no name of its own, so it offers neither.
- **The sidebar at the left or the right.** Left is the default and the list above describes it. At the right the whole sidebar mirrors: chat, sessions, bots at the outer edge. It is chosen in Settings or in the finder, kept on the device, and applies at once, with no slide of the columns. The chat stays as it is: typed text, focus, scroll place, a recording, an open request.
  - The window buttons of the Mac stay at the top left, over the chat header, which makes room for them (not in full screen). The bots column needs none. The chat header and the sessions header still drag the window.
  - The button that hides the sessions stands at the right end of the chat header, with the mirrored icon.
  - The hover card and the "Needs you", "Pinned" and "Quota" panels open towards the chat and come in from that side. The toast stays at the foot of the sessions, or beside the bots when that column is closed.
  - The offline strip comes under the chat header, on the Mac frame, so that it does not run behind the window buttons.
  - `←` and `→` between the columns follow what is on the screen.

## Settings on the Mac

A centred panel like the update panel, titled "Settings". Esc and a press outside close it, and the focus goes back. It opens from the Ortzi mark at the foot of the bots column, with ⌘,, from the finder, and from "Settings…" in the app menu. Its rows:

- **Layout:** "Sidebar" (Left, Right) and "Text size" (−, the size, +).
- **Gateway:** the address and "Disconnect", or for the demo "Leave the demo". A failure is said there. A browser and the Connect screen have no such section.
- **Notifications:** "On this Mac" (local checkbox, or the refused state with "Open System Settings"), the bots in two checkbox columns ("Bot chat" and "Sessions", 68 × 40 px cells, 22 px avatars, single-line ellipsised names), the foot line, and the editable "Push address" field at the end. Hidden in a browser and on the Connect screen.
- **About:** "Ortzi" with the version, "What's new", "Check for updates". Only in a release build. Both open over Settings and return to it.

## Chat

- His messages: an ink bubble with white text at the right. The bot's replies: plain text on white at the left, in a column of about 760 px at most.
- **His message lands:** one that he sends from this device comes up out of the composer, 8 px and scale 0.98 from its lower right with a fade, in 200 ms, and its room opens in the same time. A dimmed row (a voice note, files) becomes the message in a 200 ms fade to full. History, a chat that opens and messages from another device do not move; neither does what he reads further up.
- A steer looks like his message with a small steer mark, on the phone above the bubble at the right.
- On the phone the avatar in the header is 30 dp and has no sign, and no line stands under the header.
- Times are hidden until hover (desktop) or a drag to the left (phone). On the phone, a drag to the left moves only the message under the finger (capped at 64 dp with resistance), uncovers its own time at the right edge and slides back in 200 ms on release; tapping a message shows no time, and TalkBack exposes each message's time without dragging. On a message longer than what he sees, the time moves from its usual spot to the nearest visible edge of that message, 8 dp/px inside it, never off the message and never under what floats over the transcript (decided by the owner on 2027-01-01).
- Each message that the bot says is its own message with its own time, also when several make one reply: they stand with the gap between messages, not between paragraphs. "Replied to <bot>" stands over the first of them only.
- **How a reply comes in** (decided by the owner on 2027-01-01): text that comes faster than a steady pace shows at one: whole words, at 240 characters a second or more, the end within 2 s of its arrival, with a soft edge from full ink down to nothing over the text shown in the last 240 ms. Slower text is never held back, and the end of the turn does not cut what is still coming in. A reply that is not streaming when it first shows, and every reply with reduced motion, shows at once. A picture or file in it shows when the text reaches it. At the end of the chat the view follows; further up, what he reads stays.
- **Days:** above the first message of each day stands the day, centred in quiet grey, with no pill and no lines: "Today", "Yesterday", the weekday (2 to 6 days ago), else "14 December", with the year when it is not this year. Days are calendar days in the local time zone, and the words change as midnight passes. The first loaded message always has its day; when older messages of that day arrive, it moves up to them and what he reads stays where it is. Where the "New" separator falls on the same message, the day comes first. There is no floating date.
- **Links** show their words, underlined. Only `http` and `https` addresses open; for any other address the words stay.
- **Tables:** hairlines between rows, no outer box, columns aligned as written. No word is cut, long text keeps a readable width, and a table that does not fit scrolls sideways inside itself. On the phone a soft fade stands at its right edge while there is more.
- **Copying a message** (decided by the owner): one action copies a whole message, his or the bot's: the Markdown as the bot wrote it, formulas as written, a file or picture by its name; his words; the transcript of a voice note. A message with no words has none. It is one message, not the whole answer. See `docs/decisions/copy-message.md`.
  - Desktop: a quiet copy icon beside the time. It shows and hides with the time, on hover and on keyboard focus, and on a long message moves with it. A press shows a check for 1.5 s once the clipboard has taken the words, and no check when it refused. No row grows and no text moves. ⇧⌘C copies the last reply of the open chat, also from the composer.
  - Phone: nothing new on screen. "Copy message" is the first entry of the system's selection menu, before "Copy" and "Select all", and copies the whole message, not the selection. TalkBack offers the action "Copy message" on a message.
- **Code blocks:** a "Copy code" control at the top right copies the code alone, without the fence or a last line break, and shows a check for 1.5 s once the clipboard has taken it. The check grows in 160 ms as the copy icon goes, and back in 120 ms. Desktop: it shows on hover and on keyboard focus. Phone: it is always there, with a 48 dp target. The end of a long line can be scrolled clear of it.
- **Size of the text.** Desktop: ⌘+ (or ⌘=), ⌘− and ⌘0 step the messages, code, tables, days, the "New" separator and the composer's field through 13, 14, 15, 16, 17, 19, 21 and 24 px; 15 is the usual size. The lists, bars and menus keep their size. The size is kept on the device, and he keeps his place: at the end he stays at the end, else the same message stays in view. Phone: the text follows the font size of Android; there is no setting of its own.
- **Messages between bots:** what another bot says to this one is one quiet grey line, centred, "Message from <bot>" with a small chevron, closed until a press opens the message as markdown in a sunk block under it; it is never a bubble of his. A reply to another bot has a quiet grey line above it, "Replied to <bot>", and shows whole.
- **Subagents** (decided by the owner on 2026-12-31): where the bot started them stand their rows, between what it said before and after.
  - A row has a sign, the goal on one line, the time and a chevron. The time counts while the subagent runs, then it is how long it took. The signs: the working sign; a grey check when it finished; a red cross and "Failed · 52s", the only red; a grey dash with "Stopped · 52s" when somebody stopped it, or "Ended" when nothing says how it went.
  - Over two or more stands a small grey line: "3 subagents running", "2 of 3 subagents running". When all are over, the rows close into it, in 320 ms: "3 subagents finished · 1m 10s", "2 of 3 subagents finished, 1 failed · 1m 10s", "1 of 3 subagents finished, 1 stopped, 1 ended · 2m 05s". A chevron opens them again. In a history they are closed. With a row open they stay open until he closes them by the line.
  - One subagent alone has no line and stays a row.
  - A press on a row shows its whole task while it runs, and what it found once it is over (for a failure first the reason), in the sunk block of a message from another bot. One that says nothing of what it found keeps its task.
  - What he opened stays open, also out of sight, and does not move under the pointer or the finger. At the end of the chat the view stays at the end while rows change; further up, what he reads stays.
  - While only subagents run there is no status line, and the composer is that of a quiet chat.
  - Read aloud, the end of each is said once ("Subagent finished: <goal>"), and the running time never.
  - Desktop: rows 34 px high, the line 26 px, in the size of the chat text. Phone: rows of 48 dp at least and goals of two lines; from a font scale of 1.3 the time stands under the goal, which has four lines. TalkBack says the goal, the state and the time.
- **The status line** sits at the tail while a turn runs: the working sign, what the bot does now, the time of the turn and a chevron. It replaces itself and never stacks. It is one button and opens the steps of the turn (decided by the owner on 2026-12-31; before, it opened nothing).
  - It says what runs now: a command itself, in mono, without a leading `cd … &&`; anything else in plain grey words with its object: "Reading views.md", "Editing order.rs", "Searching for “saved_view”". Several at once: "Reading views.md and 2 more". A step that is over stays for 3 seconds when no other begins, then the line says "Working". While text comes: "Writing the reply". It is always one line of one height, cut with an ellipsis.
  - **While the chat compresses** it says "Compressing the chat", from the start of a compaction to its end, also over a step or text of the turn, and then what runs again (decided by the owner on 2027-01-02). Nothing of it stays in the transcript, and the signs in the lists, the steps and "Worked for" do not change.
  - **The steps** open over the line, the oldest first, and the one that runs is the last. A step has its words, its own time from one second on, a small grey cross when it failed and no sign when it did not. No red. While they are open the line says the kind of what runs: "Running a command", "3 steps at once".
  - The list is at most 340 px and 42 % of the window high, and never higher than the room over the line, so it does not leave the screen. It scrolls in itself, starts at its end and follows new steps only while he is at its end.
  - A press on a step shows its whole command, path or query under it, in a sunk mono block: wrapped, with a scroll of its own beyond 200 px (240 dp), to be selected and copied. What the step printed is never shown. "Only the start is shown" stands under a text that is cut.
  - **After the answer** the line goes and a small grey one stays over the reply: "Worked for 2m 18s · 9 steps", with the same steps in it, closed. It stands at the end of a turn that ended with a step. Each past turn with steps has one. A step of a turn that this device did not see has no time and no cross, because the history holds neither. "Worked" alone stands while older messages hold a part of the turn.
  - Live, the status line fades out in 120 ms and its room closes in 200 ms while the "Worked" line opens in 200 ms, with a fade 80 ms late; the reply does not jump. The line of a turn that failed comes the same way. From history nothing moves.
  - Steps that were open when the answer came stay open. What he opened stays open, also out of sight.
  - The line stays under the pointer or the finger when the steps open and close, at the end of the chat and further up; so does a step whose text opens. In a chat on the phone that is shorter than the screen the line goes down into the free room.
  - The steps open and close in 320 ms and new words come in 200 ms; both at once with reduced motion. A new step does not animate the chat.
  - Read aloud: the line, open or closed, and a step with "failed" and its time. A new step is not announced, and a time that counts is never said.
  - Desktop: steps of 28 px, in the size of the chat text. Phone: the line and each step at least 48 dp; from a font scale of 1.3 a time stands under its words and a step has two lines.
- **Steer:** a message sent while the turn runs closes the current reply where it is and shows after it. All later text goes into a new reply below.
- **Queue:** a queued message sits in a tray directly above the composer, with edit and remove. On the phone the tray is grey, without an edge, a little narrower than the composer, and goes under it. It enters the transcript when its turn starts.
- **Running tasks** (desktop): while processes or subagents run behind a conversation, one quiet grey control stands at the right end of the chat header: the working sign, "1 task running" or "N tasks running", and a chevron (it moved there from the composer's top edge, decided by the owner on 2026-12-30). A press opens a popover under it, at the right, with one row per task (a terminal or agent glyph, the title on one line, the time since it started); a second press, or a press outside, closes it. It is closed by default and goes with the last task, an open list with it. A long title gives way to the control, also in a narrow window, and the control takes its press although the header drags the window.
  - A task that the gateway can stop has a quiet grey "Stop" on its row, "Stopping…" and off while the order is out; a refusal shows its reason on the row. In the open list ↑ ↓ move, `X` stops the focused row, Esc closes, and Tab out of it closes it.
  - A press on a row shows the whole command of a process, or the whole goal of a sub-agent, and a second press closes it; a quiet chevron after the title says so. The text stands under the row's line in a sunk block (mono for a command, normal type for a goal), wrapped with its line breaks kept, scrolling inside its own box beyond 200 px, and can be selected and copied; a press or a drag in the block leaves it open. Where only the start is known, one quiet grey line says "The gateway sent only the start". Rows open on their own and all start closed. An opened text scrolls into view, without moving what is already visible; a row taller than the list starts at its line. The list scrolls within itself, up to 420 px and half the window. Enter and Space open and close the focused row.
- **Selecting text** (desktop): the text of every message, code block, receipt and opened "Message from" block can be selected and copied, also across messages. Controls and the times that show on hover are not selectable.
- **Composer:** text field, attach, microphone, send. On the desktop also one quiet chip for the model and its effort, "Opus 5.6" and, in lighter grey, "High", which opens one drop-down for the model, the effort and the approvals (see "Model picker"; one chip decided by the owner on 2026-12-31). The focused composer on the desktop has an ink border and no ring outside it. On the phone the microphone and send share one place (the microphone when the composer is empty, send when it has text), decided by the owner on 2026-12-29.
  - On the phone one name opens everything, decided by the owner on 2026-12-31. At rest the composer is one row: paperclip, the field, the provider's mark, the microphone, and Stop while a turn runs. It opens to two rows when the field has the focus, holds text or files, a queued message is being edited, or the sheet is open: the text above, and under it one row, never a second, at any width: paperclip, the name, the buttons. It opens and closes in 200 ms without a bounce, and at once with reduced motion.
  - The name is one quiet control, 48 dp high: "Opus 5.6" and, in lighter grey, "High", with no chevron. A model with no effort setting shows its name alone. A name that does not fit is cut with an ellipsis and the effort stays whole. Before the name stands the mark of the provider that serves the model, 15 dp; at rest the mark always shows, 18 dp, in a 48 dp button before the microphone, also beside Stop (see "Model picker"). Approvals have no sign in the composer. The name and the mark open the sheet. TalkBack reads "Model Opus 5.6, provider Anthropic, effort High, approvals Ask".
  - Steer is the round arrow, like Send, and TalkBack says "Send as a steer"; "Queue" stays a word beside it. While a queued message is edited: "Cancel" as a word and a round check, "Save queued message" to TalkBack.
  - The grey lines (a refused choice, a fallback, "Use it", a file error) stand above the text, also at rest.
  - **Icons change in place:** the old icon shrinks to 0.7 and fades as the new one grows from 0.7, in 120 ms: the send button (Send, Stop, the spinner), on the phone the one place of the microphone, Send and Stop, and the save of a file chip and of the viewer. A press or a key acts at once.
  - While a turn runs, Enter sends a steer. Queue is a visible second choice. With an empty composer, the send button is Stop.
  - Stop ends the turn, removes the status line and holds the queue ("Queue held", with Resume).
  - A message that starts with a skill or a command of the bot does not steer: it waits in the queue, because a steer would reach the bot as bare text. Before he sends it, the composer says so (see "A "/" at the start").
- **A command that the gateway answers by itself** (`/context`, `/compress`): one quiet grey line, centred as "Message from <bot>", with the command and the first line of the answer, cut with an ellipsis. A press opens the whole answer as markdown in a sunk block under it. It is never a bubble of his, and this device keeps it until the app closes: the gateway stores nothing of it.
  - A `/compress` (or `/compact`) shows as this line as soon as it is sent, with the command alone and its chevron, while the status line says "Compressing the chat". A press opens nothing until there is an answer. A message he sends meanwhile waits in the queue, and the composer says so as it does for a skill.
- **A "/" at the start** of a message, with no space and no second "/" yet, lists the bot's skills over the composer, in a popover as wide as the composer. Skills only, with no heading. It is in a chat, a session and a draft; not while a queued message is edited.
  - Each row has the name, with the matched part in bold, and what the skill does in grey. "/" alone lists the most used first, without the skills that came with Hermes and were never used; a search finds those.
  - Completing a row puts `/name ` in the field, and he goes on writing.
  - While a turn runs and the message will wait, the Mac says "Waits for the turn to end", also in the smallest window, and offers Queue alone; the phone shows the quiet "Queue" button alone.
  - **Desktop:** rows of one line, 32 px, up to 322 px and 45% of the window, then it scrolls. ↑ ↓ and ⌃P ⌃N move, Enter and Tab complete (Enter on a name that is typed whole sends), Esc closes until he starts a new "/". It goes when the field loses the focus.
  - **Phone:** rows of two lines, 52 dp or more, about four and a half in sight. A tap completes and the keyboard stays. Back closes the list first. In a small window the list shrinks and the field stays in sight.
- **Voice note:** a recording state with a timer, a live waveform, discard and send. The waveform follows the sound: soft and loud speech differ in height, and silence is a row of low, still dots. Monochrome. On send the composer is free at once, and until the message is there the note stands at the end of the transcript as its bubble, dimmed, with "Transcribing…" (or, when it is refused, with the reason, "Try again" and "Discard").
- **Attached files** (desktop):
  - Added by the paperclip (several at once), by a drop on the chat pane, which shows one quiet line across it, "Drop to attach", and by a paste into the composer (a pasted picture is "Pasted image" with the time; pasted text stays text).
  - They stand inside the composer above the text field, in one row that scrolls sideways: a picture as a small thumbnail, another file as an icon with its name and size. Each has a remove control, and Backspace in an empty field removes the last one. They belong to the conversation or draft, as the typed text does.
  - Send works with files and no text. With files there is no microphone. During a turn files are not a steer: they are queued, and the composer says so. A file over one of the limits of a message is refused at once, in one quiet line in the composer (see "A message that did not go").
  - In the transcript a message of his shows its files above its text: a picture as a picture, 320 px wide at most, rounded as the bubbles, in its own proportions; another file as a chip with an icon, its name on one line and its size. A press opens them, see "Files and pictures in a message". Until the message is there it waits, dimmed; one that did not go says so as every message does.
- **Attached files:** the paperclip opens a small menu over the composer: Photos (the system photo picker, pictures only), Camera (the system camera) and Files (the system file picker, several of any kind). The keyboard stays up, the field keeps its text and the chat does not dim; a press outside, Back or the paperclip again closes it. A message takes at most 10 files, from any source. A picture from Photos or the camera whose long side is over 2560 px is scaled to 2560 and sent as JPEG, or as PNG if it has transparency; within the limit, and for a GIF or an animated picture, the bytes go unchanged. HEIC and HEIF are sent as JPEG from every source, and other files from Files and Share go unchanged. Other apps can share files to Ortzi (Home shows one quiet top bar, "N files to send: choose a chat" with "Discard", attaching them to the next opened chat or draft). A shared link or other text waits under the same bar ("1 link to send: choose a chat" for one web address, else "Text to send: choose a chat"; the files are named when both come) and goes into that composer, on a new line after what is typed there; nothing is sent by itself. Attached files sit inside the composer above the text field in a horizontally scrolling strip—rounded thumbnails for pictures and monochrome chips with icon, name and size for other files, each with a 48 dp remove target—owned by that conversation or draft; Send is active with files and no text, the microphone is hidden while files are attached, files over 64 MiB are refused immediately via metadata ("<name> is larger than 64 MB") without reading bytes, the other limits of a message are refused as they are added (see "A message that did not go"), and until the message is there it stands dimmed with "Sending…"; one that did not go says so as every message does. In the transcript, his files render above his bubble text: pictures at most 240 dp wide with bubble-matched corners and real proportions (or a chip with the name when `image` is null), and other files as chips with icon, single-line name and size. A press opens them, see "Files and pictures in a message".
- **Messages between bots:** a message from another bot renders as a centred quiet grey line ("Message from <bot>") with a small chevron, closed by default, opening in place as markdown in a sunk rounded block (never a user bubble); a reply to another bot shows one quiet grey line ("Replied to <bot>") above the full reply.
- **Running tasks:** when background tasks run, the working sign and their count stand at the right end of the chat header (a 48 dp target, TalkBack "1 task running" or "N tasks running"); nothing sits on the composer's top edge. A tap opens a bottom sheet with that title and one row per task (process/subagent glyph, single-line ellipsised title, elapsed time). The count and an open sheet go with the last task. A row with `canStop` adds a quiet grey "Stop" text control (48 dp touch height, no red or magenta, TalkBack "Stop <title>"), which shows "Stopping…" while pending and displays any refusal reason on the row; a row without `canStop` has no control. A tap on a row (48 dp) shows the whole command of a process, or the whole goal of a sub-agent, under its line, and a second tap closes it (TalkBack "Show full command" / "Hide full command", "goal" for a sub-agent); a quiet chevron after the title says so. The block is sunk grey on the white sheet, mono for a command, scrolls beyond 240 dp, and a long press in it selects text; "The gateway sent only the start" stands under a text that is not whole. An opened text scrolls into view in the same way. The list scrolls within the sheet.
- **Selectable chat text:** long-pressing text in a user bubble, bot reply, code block or opened peer block starts native system text selection with handles and Copy within that message, while taps on links, timestamps, voice bubbles and peer toggles keep their actions. The transcript of a voice note is selectable too. In a message the menu starts with "Copy message"; on selectable text that is no message (steps, tasks, subagents, a failed turn) it does not.

## A message that did not go

A message of his that the gateway did not take keeps its bubble, says why under it and can be sent again (look approved by the owner).

- **The line**, under the bubble at the right, in small grey: "Not sent · <reason>". Only "Not sent" is red (`--bad`). With no known reason it is "Not sent" alone. One that comes while the message still lands opens with it.
- **The reasons** come from the core, the same on both apps: "Hermes is restarting", "Too many messages are waiting", "The gateway cannot be reached", "Hermes did not answer", "The gateway could not take <name>", else "Hermes refused it (<code>)".
- **What he can do:** "Send again" and "Discard", and for a message with files also "Edit", between the two. Quiet text controls; on the phone 48 dp to touch.
- "Send again" takes the message to the end of the chat. A queued message is queued again. A steer goes as the send button would send it now.
- "Edit" puts the text and the files back into the composer, after what is typed there. It is refused when the two together are more than 10 files.
- A message whose turn began is never "Not sent", also when the answer to the send was lost.
- **The limits of a message** are said in the composer at once, in the quiet grey line of a file error, and the file is not added: "A message takes at most 10 files", "<name> is larger than 64 MB", "<name> is larger than 25 MB" (a picture, as it is sent), "A message takes at most 128 MB".

## A turn that failed

When the model fails, one quiet line says so and why (decided by the owner).

- It stands **where the reply would be**, on the bot's side. After a part of a reply it follows that text.
- The small cross of a failed step, "Failed" in red (`--bad`), then in grey " · <reason>", " · resets <time>" when Hermes says when, and a small chevron. A long line wraps.
- The reasons come from the core: "<provider> is rate limiting", "<provider> has no quota left", "<provider> refused the sign-in", "<provider> is overloaded", "<provider> had a server error", "<provider> did not answer in time", "<provider> does not have this model", "<provider> refused the request", "The chat is too long for the model", else "The model call failed".
- A press shows what the provider said, in a sunk block under the line, to be selected and copied; a second press hides it. The block folds open and shut as the other opened blocks do. The chevron turns. At the end of the chat the view stays at the end, so the text is in sight.
- The error never shows as a reply. A turn that he stopped has no line. There is no "Try again".
- The line "Worked for …" stands above it.
- Phone: the line is at least 48 dp high.

## Files and pictures in a message

What a bot says holds its pictures and files where the bot put them. The path is never seen: where a sentence names a file it says the name, and the file stands under that paragraph. It is the same in a reply, a message from another bot, the answer to a command and what a subagent found. A video and a sound play in the chat, and so does a bot's HTML widget (below); nothing else runs or is previewed there (decisions: `docs/decisions/media-play.md`).

- **One picture** stands alone with a hairline edge, in its own proportions and never larger than it is. Mac: 480 px wide and 360 px high at most. Phone: as wide as the text and 360 dp high at most. A very narrow or flat one is cut, so that 40 stay of its short side.
- **Several pictures in a row.** Mac: 150 px high, side by side, and they wrap. Phone: one row, 190 dp high, that moves sideways and goes to both edges of the screen.
- **On its way,** a picture has a quiet grey place, 16 by 10 until its size is known. When it gets its size, what he reads does not move: not at the end of the chat, not further up, and not under his finger.
- **A file** is a grey chip (38 px, 48 dp): icon, name, size in small grey text, and a save icon at its end. Files that follow each other stand closer together. A name that is too long is cut in its middle on the phone, as its ending says what it is. With a large font the small text goes under the name.
  - A press on the chip opens the file in the system's app. The icon saves it to Downloads.
  - A script, a program and a name without an ending are only saved: a press does that, and there is no icon.
  - On its way: a ring in place of the icon, without a measure. A press stops it.
  - Saved: a check in place of the save icon, and "Saved to Downloads" in the small text, for 2.5 seconds.
  - It failed: the small text says why ("It did not load", "No app here opens it"), and a press tries again.
  - Gone: an outline without a fill, grey, "No longer on the gateway". It takes no press.
- **A video** (his or a bot's) is a rounded box with a hairline, 16 by 9, with a play button in a dark circle in its middle and its length at the bottom right. Mac: as wide as a file chip can be (440 px); phone: as wide as the text. The video fits inside the box, on Sunk, so the chat never moves when its size comes.
  - Up to 20 MB, one in sight gets its first frame and length at once. A larger one, or one whose size is not known, shows its name and size at the top left until the press. Nothing else is fetched before a press.
  - A press plays it in place. While it plays, a dark gradient at its foot holds pause, the time, a bar to seek (a press or a drag; ← → on the Mac, 5 seconds), the length and full screen.
  - Save: a small dark square at its top right (on hover on the Mac), as the save icon of a chip.
- **A sound** is one row on Sunk, 44 px (48 dp) high: an ink play button, 34 bars of one shape that fill in ink as it plays (a press on them seeks), the time in small grey text (its size before the first press), and the save icon.
- **One thing plays at a time.** Leaving the chat stops it, and so does sending Ortzi to the background.
- **A format that the app does not play** stays a chip and opens as any file. One that fails when it plays says why in small grey text ("The video did not play. Its format does not play here.") over its chip.
- **A picture from the web** is a chip, "Picture from <host>" with "Show". Nothing is asked of that host before he presses it. The host is never cut. A picture that did not load is the same chip, with the reason.
- **His own pictures and files** open and save in the same way. On the Mac his chips stay dark.

**The viewer.** A press on a picture, his too, shows it over the whole window on the tray grey, with its name, its size and its place ("2 of 3") at the top left.

- **Mac:** Save and the close control are at the top right, and arrows stand at both sides. ← and → move, a press switches between all of it and large (its own size, or half as large again when it fits already), about the point that he pressed. Esc closes it before it does anything else, Tab stays inside, and the focus goes back to the picture. The window buttons stay in sight, and the strip at the top drags the window.
- **Phone:** two fingers zoom, up to the picture's own pixels or four times; two taps switch between all of it and 2.5 times. A swipe goes to the next picture, and while it is large it moves the picture. Back, the close control and a drag down close it. Dots say the place, up to 12 pictures. Save puts it in Photos ("Saved to Photos") and Share hands it to another app.

## A bot's HTML

A bot shows HTML in two ways, and both run locked (decisions: `docs/decisions/html-widgets.md`).

- **A widget** is an HTML file on a line `::preview{file="…"}`. It runs where the file stands in the reply, once the reply is whole: flush, with no box or edge of Ortzi's, as wide as the text and 960 px (dp) at most. Its height follows its content, between 120 and 1200. Before it comes, its place is empty and as high as it was last. It gets the chat's ink, grey, hairline and Sunk as `--foreground`, `--muted-foreground`, `--border`, `--card` (`--accent` is Ink 2), the font's name, no margin and a clear ground. While the reply streams, over 2 MB, gone or unreadable, it is a file chip.
  - When a turn ends, a widget whose file changed shows the new one in its place. The chat does not move.
  - Its buttons may ask the bot (`hermes.send`, `data-hermes-send`): the bot answers as any reply, and there is no bubble of his. Only right after his press in that widget, 500 characters at most, one a second, and only when the chat is idle. Otherwise one quiet grey line under the widget says why ("Press a button in it to ask", "The bot is busy. Ask again when it is done").
  - **What wants the internet** loads nothing, and a quiet grey line says so: "Needs cdn.example.net · Allow", with Allow underlined in ink. Allow holds for that file and host until Ortzi starts again, for `https` only; a host of plain `http` says "not https" and has no Allow.
  - A link that he presses opens in the system's browser. A script opens nothing.
  - **Phone:** at most 3 widgets run at once. Another one keeps its place and height until one goes out of sight. A drag up or down in a widget moves the chat.
- **A page** that the bot opened (`desktop_preview`) is a file chip where it opened it, live and from history: the window icon, its label or the file's name, "Page" in small grey text, and the save icon. It opened twice in one turn is one chip. The step stays in the steps. Nothing opens by itself.
  - A press opens an HTML page over the whole window on the tray grey, locked as a widget, on a white sheet with a hairline and 14 px corners, 900 px wide at most. Its name and "Page" stand at the top left; Save (the word on the Mac) and the close control at the top right. Mac: Esc closes it, and the focus goes back to the chip. Phone: full screen; Back and the close control close it.
  - Another file is an ordinary file chip. A web address is a chip with the globe icon and its host, and opens in the system's browser. A `localhost` address has the globe icon and "On the gateway's machine", and takes no press.

## Replies

What a bot says is Markdown, and a reply, a message from another bot, a command's answer and a subagent's finding draw it alike, live and from history.

- **Task lists:** a 14 px (16 dp) box with 4 px corners in place of the bullet: a hairline in Ink 4 when not done, filled with ink and a white tick when done. Read only. A screen reader says "Done" or "Not done".
- **Callouts** (`> [!NOTE]`, `TIP`, `IMPORTANT`, `WARNING`, `CAUTION`): a 2 px bar in ink at the left, the word in semibold at a smaller size ("Warning"), then the text. No colour, no icon.
- **Formulas:** `$…$` in a line and `$$…$$` on lines of their own. Money, paths and code stay text. A formula that does not parse stays as written. Mac: the system's MathML. Phone: the app's own drawing of a part of TeX; a fraction in a line reads `a/b`.
- **Code colour** in a fenced block: weight and grey only, never a hue. Keywords and keys bold, strings and numbers Ink 2, comments Ink 3. Copy gives the plain code.
- Find in chat, selection, copy and read aloud keep working. Copy and read aloud take what the bot wrote.

## Requests

- **Approval:** a card docked directly above the composer, so it cannot scroll away. It shows the title, the full command in mono and the one-line reason. Actions in this order: Allow once (primary), Always in this session (secondary), and at the far end Deny (quiet). On desktop ⌘↵ allows once. Only what the gateway takes is offered. The title says what it is for: a command, the edit of a file (its path and the changed lines), or a scheduled job.
- **Question:** the same dock, with the question, the choices as rows of the white sheet and a text field for another answer. On desktop that field is the composer below. The text of a choice wraps and is never cut.
- **More than one answer:** each choice is a row with a checkbox, and Send (primary) answers with those that are picked.
- **Questions that belong together** come one at a time, with their place before the time ("1 of 3").
- **A key, the sudo password, a master password, a one-time code:** what it is for in mono, one masked field with a round send button, and Skip (quiet). A key also says "Saved on the gateway. The bot does not see it."
- **A tool server (`manage_connections`):** what runs on the gateway in mono (for an update with a changed target, old and new with `→`), then one line explaining what it gets (or no extra line for no-field steps like turn on, turn off, remove). One masked field uses the key card layout (round send button, note, Skip); multiple fields show a small mono label above each box (masked for secrets, plain mono with its default otherwise) and a primary button (Add, Update, Replace, or Try again), the note and Skip; no-field steps show Allow (primary) and Skip. After an answer the sheet line becomes "Connecting…" with a small spinner (still with reduced motion, and asking for no frames on the phone when hidden), no fields and only Skip. On failure the line turns `--bad` ("It did not connect: <detail>.") and the fields return empty with Try again (or the round send for one key). Multiple MCP rows come one at a time ("1 of 2"). Receipts never hold a value ("Key sent · <name> added, <n> tools", "Key replaced · <name>", "Removed <name>", "Turned off <name>", "Skipped", "Timed out").
- **A login to save:** the site in mono, a field for the name, a masked field for the password, Save login (primary) and Skip.
- **Anything else:** "<bot> is waiting for you" and "Ortzi cannot show this request. Answer it in the official app." It has no actions.
- **Where the parts stand:** the white sheet holds what the bot shows: the command, the site, the choices as rows with a hairline between them. Each field that he types in is a white box of its own on the tray, under the sheet; a card with nothing to show has only the box. The buttons that answer stand on the tray under both. On the phone a box has its round send button inside, "Another answer" is such a box, and buttons that do not fit in one row wrap, so Deny can have a row of its own.
- A tall card scrolls inside itself and leaves the composer in sight.
- **A press on the title row folds the card** and another opens it. The chevron at the end of the row points down when open and up when folded (16 px grey on desktop; on the phone the app's chevron in Ink 3). Folded, the card is one line: the title (cut with an ellipsis), the time or step, the "!" and the chevron, with no action; 46 px on desktop, 48 on the phone. Ticks and typed words are there when it opens. A new card comes open, and a folded one stays folded until it is answered.
- **A fold moves as little as it can.** The body closes in 220 ms with the ease-out and the chevron turns; nothing moves with reduced motion. A chat at its end stays at its end, else what he reads does not move. The title row does not scroll with a tall card.
- The card is a grey tray with a white sheet. Magenta marks it with the "!" beside the title and nowhere else: no edge and no fill.
- **A card comes and goes in place:** one that comes while the chat is open makes its room and rises 10 px with a fade in 220 ms; an answered one fades and sinks 8 px while its room closes in 200 ms, and its receipt fades up 6 px in 200 ms, 80 ms late. A card that waited when the chat opened stands still, and the next card of a series only fades in.
- After an answer, the card becomes a one-line receipt in the transcript, such as "Allowed once · 23:41". What he typed into a masked field is never in it: "Key sent", "Password sent", "Code sent", "Login sent" or "Skipped".

## New session

A new session is a **draft**: an empty chat for one place, with the cursor in the composer. The first message creates the session. No dialog and nothing to confirm.

- The draft: the avatar, the title "New session", one big sentence in the middle of the pane, one grey line under it ("The session starts with your first message."), and the composer.
- The sentence is "Start a session with **Orbit** in **Meridian**." The two dark words are the selectors, the bot with its avatar and then a project of that bot; the other words are grey. With no project it reads "… in **no project**."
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

**The place picker** (desktop) is one flat list with one pick: a search field, the three recent places, then every place. A row is a small avatar and "Orbit › Meridian"; a bot without a project shows "No project" in grey. On desktop it is the finder in a mode that shows only places.

## Model picker

On the desktop, in place of the picker of mock round 3, the composer of a chat and of a new-session draft has **one chip that opens one drop-down** with the model, the effort and the approvals, as the phone's one name opens one sheet (decided by the owner on 2026-12-31, in place of the separate chips of 2026-12-30). It is the same at every width.

**The chip** shows the mark of the provider that serves the model, 13 px, then the model's name, then in lighter grey the level in use, "Opus 5.6 High", with a chevron. A model with no levels shows its name alone. Approvals have no sign in it. In a narrow row the chip's text is cut from its end, so the effort goes before the name, and the mark and the chevron stay. A screen reader hears "Model Opus 5.6, provider Anthropic, effort High, approvals Ask".

**The provider's mark**, on both apps, says at a glance who serves the model (decided by the owner on 2027-01-01, see `decisions/provider-mark.md`). It is a grey drawing in one colour. It is of the provider that serves, not of the model's maker: Claude through OpenRouter shows OpenRouter, and it follows what the gateway runs, also after a fallback. ChatGPT sign-in shows Codex, an API key OpenAI, Anthropic Claude. A provider without a drawing, such as an endpoint of his own, shows the first letter of its name in a thin ring. Where there is no model to name, or the gateway does not say who answered, there is no mark.

**The drop-down** is one small card with the effort as a stepped slider (decided by the owner on 2026-12-31, in place of the list, the levels and the approvals one under the other). It grows from the chip in 140 ms, 300 px wide and as high as its content, less in a low window. It opens on the side of the chip with more room and stays on it. From the top:

- **The level** in use in large type, "X-high" for extra high, and under it the model's name with a chevron.
- **The slider:** one stop for each level that the model really has, in the gateway's order. The part up to the level is ink, the rest grey. The level shown follows the pointer; the change is sent once, on release, and only if the level changed. A refused level puts the slider back. A model with no levels has its name alone, larger, and no slider; with one level there is its name and no slider.
- **Approvals:** one row with the title, the choice in use and a chevron. See "Approvals".

The model's name and the approvals row each open a page in the same drop-down, which takes the height of the page in 200 ms with no bounce, at once with reduced motion. The edge at the chip does not move. A choice on a page goes back to the card. A press outside only closes.

**The models** are a page of 372 px:

- A search field, "Search models". It has the focus. Before it a chevron goes back, when he came from the card.
- The models that he keeps, in groups by provider: a check on the one in use, the name, and at the right in grey the effort that the model remembers. In a new-session draft the row of the model in use shows the draft's level. This list is what scrolls. A press on a model uses it, and the card shows its level.
- In every grouped list, on both apps, the provider's heading stays at the top while its models scroll, and a model's name is never cut: a long one goes to a second line (decided by the owner on 2027-01-01, see `decisions/model-names.md`).
- A foot: "Edit list", and the keys.
- Search reaches every model, to use one once without keeping it. The results are in groups under their provider, with the providers in the order of the list, and each row shows at the right what it shows in the list. The first result is highlighted. No match: "No model matches.".
- "Edit list" turns the list into all the models, each with a checkbox and nothing at the right; search filters it; "Done" or Esc goes back.

**Its keys:**

- A press on the chip and `⇧⌘E` open the card on the slider, `⇧⌘M` the models, `⇧⌘A` the approvals. With it open, each of the three keys moves to its own part, and closes it from there. On a model with no levels `⇧⌘E` does nothing.
- On the slider ← → (and ↓ ↑) go one level, Home and End to the ends. The change is sent once, when the keys rest for 400 ms, or at once on ↵, which also closes. Closing it or going to a page sends it too, so it is not lost, and it never goes to another model or chat than the one that it was chosen for.
- In the search field ↑ ↓ move, in the order on screen, and ↵ uses the row. A row that the keys reach is not under a heading. In the approvals the arrows move and ↵ or Space takes the choice.
- Esc goes back from "Edit list" to the list and from a page to the card, and closes from the card. A page that a key opened closes at once, until he has seen the card. Esc there never stops a turn.
- ⇥ goes from part to part and to the buttons, and stays inside. No letter is a command while it is open.

The level in use is that of the model in use, so it changes with the model: to the level that the model remembers, else, in a chat, the chat's own or the nearest that the model has, and in a draft the one the model starts with.

When the gateway refuses a model or a level, the chip keeps the old value and one grey line under the composer says why, with the gateway's reason, until his next choice or message in that conversation. The drop-down covers that line, so it says it at its top too.

**A guarded model and a fallback** (both shells, in the place of that grey line; no dialog and no colour). "The chip" here is the name on the phone:

- When the gateway asks before it takes a model (a high price, terms on the data), the chip keeps the old value, and the line is the gateway's own sentence with one quiet text button, "Use it" (Enter on the focused button; on the phone a 48 dp target). A long sentence scrolls. It goes with his yes, his next choice, or a message.
- When the last turn ran on another model than the one he chose, the chip shows the model that ran and the line says so, with the gateway's reason when it is known: "GPT-6.2 Sol could not respond (authentication failed). Opus 5.6 answered." It goes when the chosen model answers again, or with a new choice.

On the phone these lines take the place of the ones above. One name in the composer opens one bottom sheet for the model, the effort and the approvals, decided by the owner on 2026-12-31 (see "Composer" for the name). The sheet stays open while he changes things; a drag down, Back or a tap outside closes it. A long sheet scrolls inside itself. From the top:

- **Model:** the first three models that he keeps, in the core's order, plus the one in use when it is not among them, with a check on the one in use; then "All models" with a chevron. A tap on a model uses it, and the effort under it follows.
- **Effort:** the label at the left, the level in use at the right, and a slider with one stop for each level that the model really has, in the gateway's order, "X-high" for extra high. The level shown follows the finger; the change is sent once, when the finger lifts, and only if the level changed. A refused level puts the slider back. A model with no levels has no effort section; with one level there is no slider. TalkBack reads "Effort, High" and changes it by steps.
- **Approvals:** see "Approvals".
- The level in use after a change of model is the one that the model remembers; else a chat keeps its own level, or the nearest that the model has, and a draft takes the one that the model starts with.
- A refused choice and the question before a guarded model also stand in the sheet, as it covers the composer's lines.

"All models" opens the model sheet; a pick there, or Back, returns to the sheet above.
- It takes about 70 % of the screen. The header row is the search field, without the focus, and the quiet text button "Edit list".
- Empty query: the models that he keeps, in groups by provider as the core gives them: a check at the left of the one in use, the name, and at the right in grey the effort that the model remembers, or nothing. In a new-session draft the row of the model in use shows the draft's level, as the composer does. An empty list is one line, "No model is on your list."
- With a query: every model, also one that he does not keep, in groups under their provider, with the effort at the right as above. The first result is highlighted.
- "Edit list": every model with a checkbox, the search field filters, "Done" goes back.
- A tap on a model uses it and goes back to the sheet above.
- When the gateway refuses a model or a level, the old value stays and one quiet grey line says why, in the sheets and above the composer's text field (two lines there at most). A choice that the gateway did not take is said with its reason until his next choice or message; any other refusal goes after five seconds.

## Approvals

Whether a chat asks before a risky action, chosen in the composer (decided by the owner on 2026-12-30). Approvals are a row and a page of the composer's drop-down on the desktop, and a section of its sheet on the phone (decided by the owner on 2026-12-31). The composer itself shows no sign of them; a screen reader still hears them there (see "Composer" and "Model picker"). White and grey only: Off is not magenta and not red.

| Where | Title | Rows |
| --- | --- | --- |
| Bot chat (sets the bot's mode) | "Approvals · every chat of <bot>" | Manual, "Ask before every risky action". Smart, "Judge each action, ask when in doubt". Off, "Run without asking". |
| Session and its draft (sets this chat's switch) | "Approvals · this chat" | Ask, "As <bot> is set: Smart". Off, "Run without asking, in this chat only". |

- A new session starts on Ask. When the bot is set to Off, its sessions show Off, and the Ask row is disabled and says "<bot> is set to Off. Change it in its bot chat."
- On the desktop the card of the drop-down has one row, the title and the choice in use. It opens a page, also with `⇧⌘A`: the title, which goes back, and the choices one under the other, a check on the one in use, each with its line; the line of a disabled one says why. A press takes the choice and goes back to the card.
- On the phone the section is the title, a control with two or three parts, and one line under it for the part in use; when a part is disabled the line says why instead. A press takes the choice and leaves the sheet open.
- There is no mark or control until the value is read from the gateway: a wrong "Ask" is the worst fault. Until then the desktop's drop-down has no approvals row, and a page of it that is open gives way to the card, and the phone's sheet says "Approvals" and "Not read yet".
- In a bot chat whose own switch is on, the choice in use is Off, and a pick of any mode turns that switch off.
- A change that the gateway refuses leaves the old value, and the grey line of the composer says why.
- The switch of a new session is set before its first message. If it cannot be set, the message still goes, and the line says so.

## Projects collapse

- A project header is a chevron, the name and the count. The whole header toggles. The "+" is its own target.
- A collapsed project keeps its count and shows one sign for what is inside: needs you, then working, then unread.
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

## Quota

How much is used of each AI provider's quota, and when it resets. Decided by the owner on 2026-12-31, from a prototype. Greys only until the owner approved colour and bot faces on a drawing (2027-01-01). Magenta still means only "needs you".

- **Colour** says how much leeway is left: under 50 % used none, from 50 % amber (`--mid`), from 75 % red (`--bad`). It colours the lit strokes and the percent of a limit, and the meter bar of a login. An old reading has none. No dot, and no green. The core says the level; both apps only paint it.
- **The meter** is always in sight: one thin bar for each login, as high as what is used of its tightest limit, and a dot for a login with no reading. Six at most, those with a reading first. With no provider there is no meter.
  - Mac: over "Ortzi" at the foot of the bots column, which stays in sight over a long list. Hover or a press opens the tally beside the column, like "Pinned".
  - Phone: in the top bar of Home, before Search. A tap opens the tally as a bottom sheet.
- **The tally** has a block for each login: the provider, whose login it is when the provider has more than one (an account's label in grey, or else the faces of its bots), then a row for each limit with its name, twenty strokes, the percent used and the time of the reset. One stroke comes on for each 5 % that is used. The heading row stays while the rest scrolls.
  - 75 % used or more: the percent is bold. 100 %: the time of the reset is bold too.
  - **Faces** stand on the provider's line in place of the bot names, in the order of the names, half stacked with a white edge: 22 dp and 4 dp over on the phone, 18 px and 5 px over on the Mac. Up to six bots all have one; from seven on, five faces and "+N". A press shows the names on a line under the heading and a second press hides it. TalkBack and a screen reader say the names; on the Mac a hover does too, and the keyboard reaches the faces. On the phone the place that takes a touch is 48 dp and takes no room.
  - The time is "17:50" today, "Mon 04:00" on another day, and "12 Jan" more than six days away.
  - An old reading is lighter and says "read at 14:16". Without numbers a block says "Limited until 15:30", "Reading…" or "No reading". It never shows a guessed number.
- With a large font on the phone the strokes give way first, then a name takes a line of its own over its numbers.

## The connection

Decided by the owner on 2026-12-30: a small sign at once, and the strip after three seconds only if there is still no connection.

- **The sign** shows from the moment of a loss, and from the moment that he comes back to an app without a connection. It is gone when the gateway answers or when the strip comes. A grey ring of 11 px that turns in 0.9 s, with a fade of 180 ms. Nothing on the screen moves for it. Read aloud it is "Connecting".
- **It must not read as a bot at work.** So it never stands beside a bot's name or avatar: it stands beside the app's own name, and where that name is not in sight it says its word, "Connecting…", in small grey type.
  - Phone, Home: beside the title "Ortzi". A chat: at the right end of the second line of the header, over the end of a long path and never over the title. "See all": the same place, on the line "All sessions". A new session, a chat that loads and the search: at the right of the header.
  - Mac: beside the Ortzi mark at the foot of the bots column. While that mark is scrolled out of sight (only without a quota meter), and in a browser, which has none: with the word at the right end of the title in the chat header, over the end of a long title.
- **Meanwhile everything stays**: the status line and the tasks of a running turn, the composer, every button. What he does waits and goes out when the gateway is back.
- **The strip** comes over the chat (on the Mac with the sidebar at the right, under its header), and on the phone over Home too, when there is no connection after three seconds: "Offline" with the reason, or "Connecting…" while the first connection after a start is being made. After a loss, a try that hangs is "Offline", not "Connecting…". A refused token or password is said at once.
- Each time that he comes back to an app that is offline, the sign has its three seconds again before the strip.
- **Retry.** Where the strip says "Offline" it has a "Retry" button, in every place that the strip shows. A press tries at once: the strip stays and says "Connecting…" with the small turning ring, with no reason and no button, until the gateway answers, 3 s at most. Then it says "Offline" with the reason and the button again. Picked by the owner from two prototypes.
- There is no button where a press cannot help: after a refused token or password, and while the gateway asks to wait before another sign-in. Mac: the strip keeps its 28 px, the button follows the text. Phone: the strip is 48 dp plus its line in every state, and the button is a 48 dp target at its end.

**At a start**, approved by the owner on a prototype on 2026-12-31:

- **The list of the last run shows at once, and looks as usual.** Only the sign and the strip above say that it is not fresh. No grey text, no badge.
- **Unread marks show. "Working" and "needs you" do not**, nor their counts, until the gateway says so. A request then comes in at the top as a new one does.
- **A chat opens when the gateway answers.** While offline its place says "This chat opens when the gateway answers." in the place of "Loading…".
- A session cannot be archived until the gateway has said that it is not at work: "Waiting for the gateway".
- A chat that is open and that the gateway no longer has gives way: on the Mac to its bot's chat, on the phone to Home.

## Updates on the Mac

Only a release build looks for updates: at start, every six hours, and from "Check for updates…" in the app menu. White and grey only: an update is not "needs you".

- **The line:** "Update available · 1.2.3", small grey text at the foot of the bots column, in sight also over a long list. In the rail it is a small grey arrow with the same words on hover.
- **The panel:** a centred panel with the notes of every version after his, newest first, then "Later" and "Update and restart". "Later" hides the line until the next start.
- **Not sent:** when there is typed text, a file, a voice note or a queued message, a grey sentence above the actions says that the restart loses it.
- **Download:** a thin bar and the percent take the place of the actions, and the panel cannot be closed. A failure says why in the panel, and the app stays as it was.
- **"What's new":** the same panel, once at the first start after an update, with the new notes. It is also a row in the finder, with the whole changelog.
- **"Check for updates…"** opens the panel with what came of it, also before a sign-in. "Check for updates" and "What's new" also stand in Settings.

## Updates on the phone

Only a release build checks for updates (at start, every six hours while open, and from "Check for updates" in Settings); a debug build shows none of this except "What's new". White and grey only.

- **The line:** "Update available · 1.2.3", one quiet grey line at the foot of the home list.
- **The sheet:** the notes of every version between installed and target (newest first), a one-line notice before Android's first-time "allow installs from Ortzi" prompt, and "Later" (hides the line until the next start) with "Update".
- **Download and install:** downloads the APK into app cache with progress in the sheet, then hands it to the system installer through `FileProvider`; a failed download says why and leaves the app as it was.
- **"What's new":** shown once at the first start after a version change with the new version's notes, and available in Settings showing the whole bundled changelog.
- **"Last recording":** in a debug build only, one quiet grey line in Settings under the version: the recorder that ran, how many level samples it took, the lowest and highest raw peak, and how many samples reached the screen.

## Finder

- Desktop: ⌘K opens a centred panel of about 640 px. Phone: the search icon in the top bar opens a full-screen search.
- Empty query: "Waiting for you" (every chat that needs him, the longest waiting first, then every other unread one, the latest active first, but not the chat on screen that reading is about to clear; no limit), then "Recent", the five of the rest that were active last, then "Bot chats", the others. Sessions and bot chats of all bots together, none archived, each once. Nothing waits: no group. On the Mac the first row is selected, so ⌘K ↵ opens what has waited longest; when nothing needs him it opens the latest unread chat, and again the next one. With a query: matches, then "New session" for a matching place (at most three rows), then a dimmed "More" group with archived sessions and the reason on each row.
- Matches: title matches at the start of a word, then mid-word ones, then those in the place or preview; within each, the latest active first.
- Each row: sign, title, path, time. ↑ ↓ and ⌃N ⌃P move, ↵ opens, Esc closes.
- **"In messages"** (approved by the owner on a prototype, 2026-12-31): the chats in which the words were said, from three letters on. It stands after "Sessions" and comes a moment later than the rest: the highlight stays on the row that he is on, and ↵ before it comes takes what he sees. "Nothing matches" waits for it.
  - One row per chat, the latest active first, and no chat that a group above already has. An avatar, the title and the place, and on one line below them the words around the match, the match in bold ink. "You: " stands before them when they are his own. On the Mac the place is beside the title, on the phone under it. An archived chat stands among them, quiet, with "Archived".
  - On the phone the words take a second line, or more, where the match would else be out of sight: a narrow screen, a large system font. No row is cut in height.
  - A result opens its chat at the newest message that holds the words, however far above it is. On the Mac the find bar is open on it. On the phone there is no bar: the words are marked in that message until he leaves the chat.
- **Find in a chat** (Mac; approved on the same prototype): ⌘F opens a white pill of 340 px that floats at the top right of the chat and moves nothing: the field, "1 of 5", "Earlier match", "Later match" and "Close find".
  - It counts messages, not places, and 1 is the newest. ↵ goes to the older one and ⇧↵ to the newer one. Case and accents do not count, and a message holds every word, in any order.
  - All matches in sight are marked in light grey, those of the message that he is on in ink. In a bubble of his: a light veil, and white.
  - At the oldest loaded match ↵ loads older messages and goes on. When none of the loaded ones has a match the bar says "↵ looks further back", and "Looking…" while it does. "No match" only when nothing older is left or can be asked for.
  - A message from another bot opens for its match. What a command, a skill or a subagent printed does not count, and its row stays closed.
  - The view moves only when the marked words are not in sight, and then they stand in the middle, also in a message taller than the view. It closes when he goes to another chat. A new session draft has none.
- **Commands** (desktop): what the app can do now is a group "Commands" above the other groups, each with its keys at the right; ↵ runs it where he was when he opened the finder. The core decides what matches and in what order. With an empty query the group stands at the end and holds only "Keyboard shortcuts" and "What's new". "Settings", "Quota" and "Move the sidebar to the right" (or "to the left") are among the commands. "Quota" opens the tally, also with no meter: then it says "No reading yet."

## Push on the phone

- Encrypted Web Push arrives over FCM (`docs/push.md`). Each conversation has one notification, tagged with its id, under one Ortzi summary.
- **Channels:** "Needs you" (`IMPORTANCE_HIGH`) for approvals, questions, sudo, secret and vault prompts; "Bot replies" (`IMPORTANCE_DEFAULT`) for `reply`.
- An approval, question or other prompt shows what is asked and where (session title or "Bot chat"). A tap opens the conversation with the card docked, also from a killed app and over an open app.
- A reply in a bot chat shows the bot and the start of the reply. A tap opens the bot chat.
- A later `show` replaces the conversation's notification in place (`alert: false` updates silently); a `clear` removes it, and removes the summary when none remain. An unknown `v`, `type` or `kind` shows nothing.
- **Permission card** (after sign-in, on Android 13 and up when notifications are not yet allowed): a tray card (`--tray`, radius 20 dp) at the top of Home, "Get a push when a bot needs you", one short grey line, primary "Turn on" (opens Android's prompt) and quiet "Not now". Shown once until answered or dismissed.
- **Settings** (phone): adds a "Notifications" row above "What's new" showing "On" or "Off" and a chevron. Tapping opens the **Notifications** sheet (decided by the owner on 2027-01-01):
  - "On this phone" with the app's `CheckBox` (turning it off deletes the device at the daemon; turning it on registers it again). When Android blocks notifications, it shows "Off", a note and an "Open Android settings" button. On a phone without Google Play services, or a build without Firebase/relay config, it shows "Off" and says why.
  - Under a hairline, every bot in two checkbox columns ("Bot chat" and "Sessions", 72 dp cells, 28 dp avatars, single-line ellipsised names). A press patches one switch on the daemon; a failed patch keeps the old value and says why in one grey line under that row.
  - The foot note explaining both columns ("The same on every device."), and the **Push address** field at the end of the sheet.
- Quick actions on notifications (Deny, Allow once, Reply) remain a stretch goal.

## Push on the Mac

- No push reaches the Mac (`docs/push.md`, section 6). While Ortzi runs and its window is not active (and no other device is active), the core drives macOS notifications from its own gateway connection using the same rules as the push daemon: a new request in any conversation, or a finished reply in a bot chat (a reply in a session, a failed turn, a stopped turn and `[SILENT]` open nothing), filtered by the per-bot switches read from `GET /v1/settings`.
- One notification per conversation, replaced in place on changes and removed when the request is answered anywhere, when the conversation is opened on the Mac, or when another device reads the bot chat. One alerting notice per conversation in 2 minutes; later changes replace silently.
- Titles and text match the phone (`<bot> wants approval`, `<bot> asks`, `<bot> needs sudo`, `<bot> needs a secret`, `<bot> needs vault access`, or `<bot>` for a reply; one-line description/command or start of the reply).
- A click brings the main window to front, unfolds its project if collapsed, and opens the conversation with the request card docked or the bot chat.
- Permission is asked the first time a notice would show, or when "On this Mac" is turned on in Settings. Turning "On this Mac" off suppresses macOS notifications locally without changing the daemon.
- **With the current Tauri notification plugin on macOS:** answered notifications stay in Notification Center until he clears them; silent updates for a conversation whose banner is already up are skipped so only one banner appears per conversation until it is answered; and the refused permission state cannot show (the plugin always reports granted). Native macOS notifications follow.
- **Settings** (Mac, approved `checks.html` Mac tab): adds a **Notifications** section between Gateway and About with "On this Mac" (or `"macOS blocks Ortzi’s notifications"` + `"Open System Settings"` when refused), the two-column bot checkbox table (`Bot chat` and `Sessions`, 68 × 40 px cells, 22 px avatars, single-line ellipsised names, per-row grey error line on failed patch), the foot line, and the editable **Push address** field at the end.

## Keyboard

Desktop. Everything can be done without the mouse. The owner approved the map; it lives in one list in the code (`desktop/ui/src/ui/keymap.ts`), and the help sheet, the key caps and the finder's commands come from that list.

- **Two kinds of keys.** A single letter acts on what has the focus, and never fires in a text field, a menu search, anything else that is written in, or the composer's drop-down. A key with ⌘ (or Ctrl) works everywhere.
- **Esc** does one thing per press. An open layer takes it first (the finder, the find bar also when the focus is elsewhere, the help sheet, a menu, a popover, a dialog, the running tasks, a title being renamed, a filter with text in it, the edit of a queued message). Then, if a turn of the open chat runs, Esc stops it, also from the composer, which keeps its focus and text. With no turn it leaves a field first, or leaves an empty draft. A held Esc stops nothing. During a voice recording or an input method composition it stops nothing.
- **One thing has the focus at a time, and it always shows:** a dark 2 px ink ring. The composer shows it with an ink border.
- **A focused row shows at most three key caps**, at its right end, in place of its time where it has one. They are the most used for that kind of row: a session ↵ E R (no E where it cannot be archived), a project header ↵ C, a bot ↵ P, the bot chat ↵ U. Every other key of the row still works and is in the help sheet. The rail has no room for caps.
- **The help sheet** opens with `?` or ⌘/. It shows the group of where he is first. There is no hint bar.

**Copy.** ⇧⌘C copies the last reply of the open chat, also from a field. With no reply, or a new session draft, it does nothing.

The browser owns ⌘N, so Alt+N and Alt+Shift+N also start a new session, in place and by choosing.

**Back and forward.** ⌘[ goes back and ⌘] goes forward through the places of this visit: an open conversation or a new session draft. The finder, the help sheet, menus and popovers are not places. A new move after going back drops what was forward. A place that is gone (an archived session, a removed bot) is skipped, and so is a draft that was left empty. A draft that became a session is that session. At either end the keys do nothing. The finder offers Back and Forward when there is somewhere to go. The keys work by the character, so a layout that needs Option to type a bracket works, and by the physical bracket keys where they type nothing that another shortcut uses.

**Tab in the finder** is ↓ and Shift+Tab is ↑, in every mode. Tab never takes the focus out of the finder.

**Find.** ⌘F opens the find bar of the open chat, also from a field. Pressed again it goes back to the bar with its text selected. Where there is no chat it does nothing, and it never opens the browser's own find. ↵ is the older match and ⇧↵ the newer one. When the bar closes, the focus goes back to where it was.

**Settings.** ⌘, opens Settings from anywhere.

**Size of the text.** ⌘+ (or ⌘=), ⌘− and ⌘0 work everywhere, also in a field. The help sheet lists them and the finder offers them.

**Phone.** Back walks the same history, without forward. Home is the root: going there ends the history, so a chat opened from Home or from search goes back to Home.

## Accepted as built

The owner approved round 3 as a whole. He did not comment on these points one by one. They are cheap to change:

- The phone tree shows no session times. The finder still shows them.
- A new session sorts above the needs-you rows of its project.
- The chat shifts sideways on desktop when he moves between a bot with sessions and a bot without.
- The rule that only an idle session can be archived.

## Not designed yet

The mocks do not cover these. When the build reaches one, propose the smallest design that follows this file, and show it to the owner:

- First run: the gateway address and sign-in.
- Empty states: no bots, a bot chat with no messages.
- Content in messages: long output.
- How unread state and the recent lists stay equal on two devices.
- A narrow desktop window.
- Android details: notification channels, predictive back, the keyboard over the composer and the sheets.

## Not checked in the mock

- Round 4: a real phone, Safari and the Mac app. How the signs look on his own avatars. Eight bots at work on a slow phone.
- A real phone and a real keyboard. Reduced motion. The ⌘ variants of the keys.
- How the opening and closing of the sessions column feels to the eye.
