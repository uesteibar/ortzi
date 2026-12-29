# Decisions

Choices made while building, where the documents did not decide. One line of reason each.

## I0 · the core seam

- **No method is asynchronous; effects arrive through the listener.** One ordered channel means a patch can never overtake its snapshot, and Kotlin and TypeScript get the same shape.
- **`createSession` returns the new id and the core opens the conversation.** The snapshot then comes the same way as every other.
- **Patches are the difference between the state and what the listener has.** One place makes them, so they cannot drift from the snapshots.
- **`archiveChanged` is a patch beyond the brief's list.** Without it a patched snapshot would not equal a fresh one.
- **A message sent while an approval waits goes to the queue.** The turn is waiting, so there is nothing to steer.
- **A typed message answers an open question.** The mock does this.
- **The preview of a conversation skips a reply that is still streaming.** Otherwise the whole roster is pushed for every word.
- **Opening does not mark a conversation read; closing does.** The mock does this, and the "New" separator needs it.
- **`mark unread` on an open conversation survives closing it.** Otherwise the intent would have no effect.
- **Stop without a queued message does not hold the queue.** There is nothing to hold.
- **A project lists sessions created here first, then needs you, working, unread, the rest, each by recency.** The mock's order, made total.
- **The phone's short list is every row with a mark, filled to three by recency (`inShortList`).** Order rules live in the core.
- **A new session's title is its first message, cut at 44 characters.** The mock does this; a real gateway names sessions itself.
- **Model ids are `provider/name` slugs in the fixture.** A shell treats them as opaque.
- **The bridge protocol (`Call`) lives in the core.** A Tauri shell can reuse it without the CLI.
- **The bridge has no origin check.** It listens on 127.0.0.1 and serves invented data only. (Changed in I1.)

## I2-DESKTOP-1 · desktop UI

- **What a later task builds is drawn and disabled (search, the "+" buttons, "New session", attach, voice, model).** The layout is then the mock's from the start.
- **Esc cancels the edit of a queued message.** The mock has no way out of the edit other than sending it.
- **An error from the core shows as one line above the composer.** The mock has no error state.
- **A voice note shows as "Voice note m:ss ·" before its text.** Playing audio is not part of this task.
- **Alt+digit does not open a bot, although the mock does.** On a Spanish Mac layout Option+2 types "@", and the brief asks for ⌘ and Ctrl only.
- **Typing with nothing focused goes to the composer.** The mock does this.
- **The session filter matches titles in the UI.** It only hides rows, so the core's order stays.
- **The named bot column has 7px of right padding, not 8px.** With the mock's 8px a 56px row overflows its 55px box.
- **The transcript keeps fractional row heights.** Rounded heights move the gaps off the mock's by up to 2px.
- **oxlint is the linter, and jsdom is there for the sanitiser test.** Both are the smallest tools that do the job.

## I3 · Android 1

- **Bots start collapsed on first launch; open bots and collapsed projects persist in `SharedPreferences`.** Shows the collapsed-bot session-work line on first view and lets a fresh process prove opening a bot and collapsing a project across restarts.
- **Editing a queued message loads it into the composer with Save and Cancel (`editQueued`, or `removeQueued` when emptied).** Uses the core's queued-edit intent without adding a dialog.
- **Android lint ignores `NewApi` on the generated `ortzi_core.kt` binding file.** UniFFI 0.33 already guards `java.lang.ref.Cleaner` behind a runtime `Class.forName` fallback on API 28–32.
- **Monochrome ring placeholder for the launcher icon.** Fits the neutral palette until an app icon is designed.

## I1 · a real gateway

- **`Roster.connection` is optional, and none means online.** The core always sends it; a required field would stop both shells from building, and their files are not this task's.
- **The bridge takes only pages of this machine.** With `--gateway` it serves real conversations, and any web page can open a socket to 127.0.0.1.
- **The gateway types are written by hand, and a test checks every method name against a pinned contract.** Few methods are used, and both recorded versions must parse.
- **With a token the core offers no WebSocket subprotocol.** The gateway selects none, and a strict client then fails the handshake.
- **A full snapshot is sent again when patches cannot say what changed.** Stored rows can differ from what was streamed.
- **The status line stays until the stored rows of the turn are there.** The reply settles and the line goes in one step.
- **What is on the gateway at start is read.** Unread is held in memory, and a bot chat's newest row can be a moment later than its `last_active`.
- **A bot without a bot chat shows, and a message to it is refused.** Creating a session is a later brief.
- **A message that could not be sent keeps its bubble and gets a "Not sent" line.** It must not vanish.
- **An approval that waits is titled "<bot> wants to run a command".** The mock does this.
- **`send` in the CLI prints the snapshot before the patches.** Patches can then be applied.
- **`conversation` on the bridge answers at once, also before the rows are read.** It is what the seam says; the rows follow.

## I3 · Android 2

- **Search shows a clear (`×`) button when a query is entered.** Matches the Place and Model sheets and avoids backspacing on a phone.
- **Search bot-chat rows display `FoundConversation.path` (`"Bot chat"`) directly from the core view model.** Follows `docs/design.md` and keeps the shell free of roster joins.
- **Long-press sheet on a bot row orders actions as Open, Mark unread/read, New session.** Follows the Android 2 brief's explicit action order.
- **Leaving an empty draft opened from a conversation's `+` button returns to that conversation; once sent, Back always returns to home.** Keeps accidental taps reversible without ever returning to an empty draft after creation.

## I3 · Android 3

- **Gateway credentials use a small Android Keystore AES-256-GCM wrapper with no new library, excluded from Auto Backup and device transfer.** Avoids deprecated `security-crypto` and extra dependencies while keeping secrets out of plain preferences and backups.
- **Demo mode for the existing fixture tests starts via `MainActivity.EXTRA_DEMO_MODE`.** Lets the 18 existing tests open Home directly while normal launches and Connect tests start on Connect.
- **Live rig tests on the emulator reach the loopback rig via `adb reverse` (`http://127.0.0.1:<port>`).** Stock Hermes 1.0.5 rejects `Host: 10.0.2.2:<port>` on a `127.0.0.1`-bound rig with WebSocket close `4403`, so `adb reverse` tests against an unmodified stock rig.
- **The snackbar overlay lives in `OrtziRoot` and refused intents keep the composer text.** Refusals from Chat, Draft, Model sheet and Home are all visible and never discard typed text.
- **A `"Not sent"` receipt renders right-aligned under his bubble in `--bad` without a checkmark.** Distinguishes failed sends from settled-request receipts.
- **Connect screen, connection strip, and long-press Gateway/Demo sheet follow the round-3 light monochrome tokens.** Minimal design for the undesigned screens in `docs/design.md`, submitted with screenshots for owner approval.

## I1 · core 2

- **A message sent while the queue is held goes to the end of it and resumes it.** The stock gateway lifts the hold on any new message and runs the held ones first.
- **A steer that a stop makes the gateway drop keeps its bubble with the "Not sent" line.** Sending it again would lift the hold on the queue.
- **The row in which the gateway notes that a turn did not complete is not shown.** He stopped it, and the reply he saw stays.
- **`createSession` waits for the gateway, at most four seconds.** The gateway chooses the id, and the call has to return it; a second name for the session would cost much more.
- **A model or an effort that he chooses during a turn is sent again when the turn ends.** The gateway says it will apply it later, and on 1.0.5 it was seen not to.
- **A change that the gateway refuses goes back without a message.** The seam has no place for one, and the composer shows what is true.
- **A session that names no effort shows High.** The gateway does not say what the effort of the bot is.
- **A bot that has no Bot Chat yet takes no message.** Making the first chat is not an intent of this brief.
- **A steer stays a steer on the device that sent it, also when the gateway stores it as a plain message.** His bubble does not change under him; another device shows what is stored.
- **A receipt shows only on the device that answered.** The gateway stores none.
- **While offline, an open turn still shows as running.** The conversation keeps what it shows; the reconnect tells what became of it.
- **A caller that waits for the gateway, like the CLI, fails as soon as it is said to be offline.** A wrong token must not take the whole wait.
- **The live test cuts the connection with a TCP relay of its own.** It needs no test-only hook in the core.
- **The live test drives the CLI's `serve`, not one-shot commands.** A command that ends cannot watch its own steer.
