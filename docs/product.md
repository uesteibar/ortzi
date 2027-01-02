# Ortzi · product

This file is the product contract. A change to it needs the owner's decision.

## What Ortzi is

An opinionated client app for a self-hosted Hermes Agent gateway. It is for the owner first. It has only what he needs, the way he needs it. For everything else he opens the official app.

## Why it exists

- **Navigation.** He wants bots first, then each bot's sessions by project, and a fast finder. No current app has this.
- **The phone.** He wants a push when a bot waits for him or answers in a bot chat, and voice notes.
- **Trust.** Current apps show messages in the wrong order, show "working" on the wrong chat, and let approvals go unseen.
- **Noise.** Tool calls and thinking blocks fill the screen.
- Speed is not a pain today. It is a quality bar: the app must feel instant.

He builds it even if the official apps fix their bugs. His navigation, noise level and notification rules are taste that upstream will not ship.

## Words

- **Bot:** a named Hermes agent with its own memory and skills (a Hermes profile). He has about eight.
- **Bot chat:** the one permanent conversation of a bot.
- **Session:** any other conversation of a bot. It belongs to one project or to none.
- **Project:** a group of sessions of one bot.
- **Conversation:** a bot chat or a session.
- **Place:** where a new session starts: a bot, or a bot and a project.
- **Needs you:** a conversation where an approval or a question waits for him.

## Product rules

1. **State belongs to the conversation.** A bot row shows the state of its bot chat only. Work in the bot's sessions never makes the bot chat look busy. Session work may show as a second, quieter mark that cannot be confused with the first.
2. **Order is always correct.** The same bubbles show in the same order while a turn runs, after a reconnect and from stored history. A steer closes the reply above it, and the reply continues in a new bubble below.
3. **Low noise.** The transcript shows his messages, the bot's replies, steers, voice notes, the subagents that a bot started, a card for each page that a bot opened, where it opened it, and the receipt of an answered request. A running turn shows one status line: it says what runs now, and opens the steps of the turn. After the answer one small line stays, which opens them again. A turn that failed leaves one quiet line that says why. The transcript never shows what a tool printed, thinking, token counts or cost. (Changed by the owner on 2026-12-31. Before, the line left no trace.)
4. **A request cannot be missed.** An approval or a question shows in "Needs you" wherever it is, stays docked above the composer, and reaches the phone as a push. The push part comes after the review of the proof of concept (`plan.md`, increment 7).
5. **The place comes from where he is.** Nobody picks a bot and then a project to start a session.
6. **Stock gateway only.** Ortzi uses the gateway's own protocol. It needs no Hermes plugin, and it works next to the official apps on the same sessions.
7. **Nothing depends on upstream.** No contribution to Hermes, no plugin for the official app, no fork of it.

## v1

**Platforms:** Android and macOS, equally important. Linux desktop ships but is not gated. iPad comes later.

**In v1**
- Bots, bot chats, and sessions by project, with a working state per session.
- Chat with correct order, the status line, stop, steer and queue.
- Model and effort switch, with a searchable model picker.
- Approval selector: the bot's mode in its bot chat, and Off for one session. (Decided by the owner on 2026-12-30.)
- Approvals and questions in the app.
- A new session in one step, in a bot or in a project.
- Archive a session. Mark a conversation unread or read.
- The finder: ⌘K on desktop, search on the phone.
- The finder also finds what was said, and `⌘F` finds text in the open chat on the Mac. (Decided by the owner on 2026-12-31.)
- Voice notes, through the gateway's own transcription.
- Files can be attached to a message. (Decided by the owner on 2026-12-29.)
- Rename a session. A message from another bot shows as one quiet line that opens. (Both decided by the owner on 2026-12-29.)
- The bot with the latest activity comes first, and he can pin bots to the top. A chat shows what runs for it: background processes and sub-agents. (Both decided by the owner on 2026-12-29.)
- The transcript shows the subagents that a bot started, where it started them: each one shows when it finishes and what it found. (Decided by the owner on 2026-12-31.)
- The status line says what the bot runs, reads, edits or searches now, and opens every step of the turn. After the answer a small line says how long the turn worked and opens the same steps. (Decided by the owner on 2026-12-31.)
- On the Mac, the sidebar on the left or the right. (Decided by the owner on 2026-12-31.)
- Quota tally: how much is used of each AI provider's quota and when it resets. (Decided by the owner on 2026-12-31.)
- Skills by name: `/` in the composer lists the bot's skills. (Decided by the owner on 2026-12-31.)
- Pictures and files from a bot show in the chat, and open or save. (Decided by the owner on 2027-01-01.)
- Video and sound play in the chat. Replies show task ticks, callouts, math and code colour. (Decided by the owner on 2027-01-02.)
- A bot's HTML widgets run in the chat and its pages open in Ortzi, locked; the internet is asked first. (Decided by the owner on 2027-01-02.)

**After the review of the proof of concept**
- Push on the phone, through Ortzi's own relay: approvals and questions in any conversation, and replies in a bot chat.

**Next (not in v1)**
- Auto-continue after a quota reset.

**Not built (he opens the official app)**
- Agent Screen, the settings of Hermes, group chats, dark theme.

## Stop rules

- **(a) Use.** Two weeks after go, he chats from Ortzi daily on the phone and on the desktop, or the project stops. Go is the day the PM session starts.
- **(b) Upkeep.** A Hermes upgrade costs at most one day of fixes.

## Accepted decisions

Decided by the owner on 2026-12-28 and 2026-12-29.

1. One Rust core holds protocol, state and rules. Rust is a means, not a goal.
2. Android is native Jetpack Compose on the core, through UniFFI.
3. Desktop is a web UI in a Tauri shell on the core. Snappiness is a hard bar. If Tauri misses the speed gate on macOS, GPUI is the fallback, and that switch is his decision.
4. A small daemon of his own runs next to the gateway. The stock `hooks.outbound` webhook feeds it. No Hermes plugin.
5. **Push relay:** Ortzi has its own relay and its own Firebase project. Push is built after he approves the proof of concept, so the proof of concept has no push. (Changed on 2026-12-29. Before, the proof of concept was to borrow a relay that he runs for another app.)
6. Audience: The owner first. v1 builds nothing for other users, but keeps the seams: no hard-coded host, a relay URL from configuration, standard sign-in.
7. The phone layout is the tree. The desktop layout is the rail of faces, then a sessions column.
8. The design is `design.md`: the screens and flows of mock round 3, the look of mock round 4.
9. The core and both shells are built in parallel from day one.
10. The PM session merges its own pull requests. Up to three coding workers run at the same time.
