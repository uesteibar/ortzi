# Decisions

> Closed to new entries: write new decisions to `docs/decisions/<branch-or-topic>.md`.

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

## I2-DESKTOP-2 · finder, new session, model picker, archive

- **`E` archives only the focused session row, not the open conversation.** With nothing focused, a letter goes to the composer.
- **Typed text moves to a newly picked place only when there is some, and then replaces what that place held.** An empty draft must not wipe text kept for the other place.
- **A draft keeps its model and effort per place for the visit.** The text is kept per place too.
- **`E` on a row that cannot be archived shows the core's reason in a toast without Undo.** The mock does this.
- **Closing the model picker puts the focus in the composer.** The mock does this.

## I2-DESKTOP-3 · the Tauri app, Connect, a real gateway

- **The app crate is not in the Cargo workspace.** `just verify` must not need desktop libraries.
- **Besides the one command for calls, the app has four session commands: status, connect, demo, leave.** They choose the core, so the seam of `docs/seam.md` does not have them.
- **The token is read from the keychain once and held in memory.** The system can ask before each read.
- **Without a keychain the token lasts for the run, and only the address is kept.** The token never goes into a file.
- **Connect waits at most 30 seconds for a gateway that says neither yes nor no.** The button must not spin for ever.
- **Leaving reloads the page, after the listener is removed.** A clean start is simpler than emptying every store.
- **A refused intent is a toast and no longer a line under the composer.** One place for every refusal.
- **What he typed while a refused message was on its way stays below it.** No text of his is lost.
- **While the core is not online the columns are drawn, also with no bot.** The connection line and the Ortzi mark must be reachable.
- **While a toast has no Undo, ⌘Z in a text field is left to the field.** It must not restore an old archive unseen.
- **The app binds no keys of its own.** The key table already takes ⌘ wherever it takes Ctrl.
- **The title of Connect uses the heading of the other headers, 15px/650.** No mock shows the screen.
- **On Linux the release bundle is a `.deb`.** It needs no tool to be downloaded.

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

## I3 · Android 4

- **A real gateway conversation with no items yet shows `"Loading messages…"` for 2.5 seconds while online before settling to `"No messages yet"`, while `chat:` placeholder chats show `"No messages yet"` immediately.** `Conversation` on the seam has no `loaded` flag, so this avoids both an empty screen and a flash of `"No messages yet"` during initial transcript load.
- **On a gateway, `createSession` runs on a daemon background thread with the draft send button showing a monochrome spinner.** `createSession` can wait up to four seconds for the gateway, so running off the main thread keeps UI responsive and blocks double-taps.
- **Queued rows in `QueueTray` are separated by a 1 dp `--line2` hairline when more than one message is queued.** Keeps multiple queued messages scannable without extra chrome.

## I2 · desktop 4

- **The Rust version is pinned in `rust-toolchain.toml`, at 1.99.1, and CI installs it from that file.** One place to raise it, and the app crate does not build with 1.96.
- **A draft that knows no model sends none with the first message.** A gateway reads its models after its first listing, and the bot has one of its own.
- **A link opens through one command of the app and the `open` crate, not the opener plugin.** The command takes `http` and `https` only and needs no capability or scope.
- **A link to anything but a web page is shown as plain words.** A link that does nothing when clicked looks broken.
- **The app refuses every navigation away from its own pages.** The webview's menu can ask for one without a click that the UI sees.
- **A conversation that has not arrived after 300 ms is said to be loading, in place of the previous one.** Most arrive sooner, and the previous one has a composer that would still write to it.

## I1 · core 3

- **A replayed turn start counts as older than the resume, unless it was also heard live.** A replay holds events from before the resume, and an end that only the resume reports must still end such a turn.
- **A late `session.resume` answer also leaves out its queue and model when the gateway has said them since.** They are the same class as `running`.
- **A roster is pushed when the models are listed, also when nothing in it changed.** A `Draft` is not pushed, and this needs no new public type.
- **The fixture's waiting chats have a running turn.** On a gateway a request always belongs to one, so both backends show no status line and `turnRunning` true.
- **`createSession` takes an empty model id as none.** A draft made before the models are listed holds one, and the core does not refuse its own draft.

## I2 · desktop 5

- **The composer under a question still says "Another answer".** The approved mock says it, and those words already tell him that what he types answers the card.
- **The composer under a card has no Queue button, and `Ctrl+Enter` there does not queue a second way.** It is the composer of a resting conversation, and `Enter` already queues under an approval.
- **A draft asked again takes only the new composer, under what he picked.** His text and his place are the shell's, and a change of the place object would move the focus.
- **A failed re-ask of a draft says nothing.** The draft on screen still works, and the next roster asks again.

## I3 · Android 5

- **Under a waiting request (approval or question), the composer stays calm with its normal `"Message <bot>"` placeholder while the question card keeps its own `"Another answer"` field.** Matches the approved phone mock, while text sent from the composer during a question still reaches `core.send` and answers it.

## I1 · core 4, signing in with a password

- **The core stores nothing and signs in with the password again when the bearer is refused; it does not use the refresh token.** No refresh-token storage in three layers yet (proof of concept). The shell keeps the username and the password in the system keychain.
- **A refused username or password is never tried again by the same core.** Retries could lock the account. To try again, a shell makes a new core.
- **A gateway that asks to wait, or that refuses a bearer it has just given, gets no sign-in for a minute.** The gateway counts ten attempts a minute.
- **A gateway without a password sign-in says `The gateway has no password sign-in`, and the core keeps trying.** No password is sent, so nothing can be locked.
- **The rig starts a password gateway on `--host LOCALHOST`.** Hermes asks for a password on any host but `localhost`, `127.0.0.1` and `::1`, compared by case, so this turns it on and still listens on loopback only.
- **A new dependency of the core also has to go into `desktop/app/Cargo.lock`.** The app crate has a lock of its own and `just verify` does not check it; CI does, with `just desktop-app-check`.

## I2 · desktop 6

- **Any failed password sign-in empties the password, not only a refused one.** The shell gets a message and no reason, and it does not read the words of one.
- **The password field has the show and hide button of the token field, and the link to the other sign-in sits between Connect and "Try the demo".** Neither is in a mock.
- **The keychain keeps one entry for either sign-in: a token as it is, a username and password as JSON.** A token kept by an earlier build still opens, and Disconnect has one thing to remove.

## I3 · Android 6

- **Password credentials use a versioned payload inside the existing Keystore AES-256-GCM blob, keeping backward compatibility with stored tokens.** Keeps all credentials encrypted in the backup-excluded preference without a second store.
- **Toggling between password and session token keeps the gateway address and clears any error; a refused password sign-in empties only the password field.** Avoids retyping the address and username while clearing the rejected secret.

## I1 · core 5, a voice note

- **The gateway gets 25 seconds to transcribe.** With the four seconds of a new session that stays under the 30 an intent may wait.
- **The core remembers the seconds of a note by the id of its bubble.** They then survive the stored rows replacing the live ones, a queued start and an edit of the queue, and nothing is stored.
- **A rig bot hears a note as the bytes of its audio (a `command` speech-to-text provider).** A test chooses the words, with no model and no network.

## I1 · core 6, faults from the first real use

- **A row that the gateway marks is told by its mark, any other note of the gateway only by the exact opening of its text.** A pasted process note with a question under it, or a note quoted in the middle of his message, stays his.
- **A note that starts a turn has no bubble and ends the reply before it.** The bot's answer shows as a reply of its own, with the same id live and stored.
- **The stored row of a note that started a turn is found by its words.** The gateway stores it under no submission id, and without it the live answer stayed beside the stored one.
- **A preview or a session name of the gateway that opens like a note shows as none.** The gateway cuts it, so the rest of the note cannot be checked.
- **A bot's face follows the rules of the official apps: the saved shape and colour, else the ones of its name.** A look that `Face` cannot say (a blobatar, an orb, a picture) keeps the face of the name, as an official app without that drawing does.

## I2 · desktop 7

- **Leaving the conversation stops a recording and keeps it; Esc does not discard one.** Nothing records unseen, and one key cannot lose a note.
- **In the app, a call with a voice note has its own command, off the main thread.** The core can take 30 s, and the window must not freeze.
- **A voice bubble shows the transcript under the mock's row, with the composer's mic where the mock has a play mark.** The core keeps the words and the length, no audio, and nothing should look like it plays.
- **The bundle asks for `com.apple.security.device.audio-input`.** A signed app runs hardened and gets no microphone without it.

## I2 · desktop 8

- **The mounted rows are measured after every render, not only when the list library hears of a new size.** A hidden window hears of none, and a kept height draws rows over each other.
- **Only a move up takes him off the tail, and 40 px from the end counts as on it.** Content that grows below him must not.
- **"Go to bottom" shows from one view above the end and jumps without motion.** The smallest button that does the job; it is not in the mocks.
- **Its dot means a new row or more reply text since he was last at the end.** A status change alone says nothing new.
- **The column of bots has no scrollbar at either width.** It is one column.

## I3 · Android 7

- **Voice note recordings use `noBackupFilesDir/voice_notes` with mono AAC-LC in MP4 (`audio/mp4`, 16 kHz, 32 kbps), deleted on send, discard and next startup.** Keeps temporary audio out of backups and small for speech while cleaning up after crashes.
- **The microphone button stays visible while typing on non-steering composers so discard can return to typed text.** Only `Queue` (during a running turn with typed text) or queued-message editing takes that slot.
- **The voice bubble shows a monochrome mic icon, 22-bar waveform and duration above the transcript instead of a play icon.** Audio files are deleted after send and playback is not in v1, so a play triangle would look broken.
- **System Back discards an active (non-sending) voice recording and returns to the composer instead of leaving the chat.** Matches the phone mock's overlay back behaviour without losing typed text.

## I3 · Android 8

- **The transcript `LazyColumn` uses `reverseLayout = true` with `verticalArrangement = Arrangement.Top`.** Conversations open directly at the newest item above the composer with no top-to-bottom jump, short chats stay top-aligned, and scrolled-up reading is anchored by item key.
- **The go-to-bottom control wraps its 32 dp white hairline circle (with optional 7 dp ink dot) inside a 48 dp clickable target.** Keeps the compact visual size while preserving the 48 dp Android touch-target rule.

## I3 · Android 9

- **On the phone composer, Send replaces the microphone when text is typed and the model chip yields with a single-line ellipsis inside a weighted slot.** Prevents a long model name from squeezing the round action button and removes the inert disabled Send button on an empty composer.

## I1 · core 7, faces, his words and the last gateway notes

- **The faces follow the official apps, in code of our own.** The Hermes source is MIT (© 2025 Nous Research), its bots plugin MIT (© 2026 Nous Research) and the blobatar library MIT (© 2026 Alain); taken are facts only: seed rules, trait names and ranges, silhouette weights, colour tones, the orb palette.
- **An orb is a disc in its colour.** Its artwork is a sprite sheet inside the official app, which the gateway does not serve.
- **The picture of a bot is its face, up to 512 KB of png, jpeg or webp.** A gif, a web address and the 160 px copy that the official apps make of a drawn face are not pictures; the drawn face shows.
- **A picture is fetched once per bot while the core lives, and again after a reconnect only if it failed.** A changed picture shows after a restart.
- **A reference shows as what it names.** A link is its address, a file, image or line its file name (with the lines), a folder `name/`, a tool its name, a terminal `terminal N`, a session its short id; `@diff`, `@staged` and `@git:` stay as written.
- **Only blocks that are known by their exact markers are taken from a message of his.** The kept task list, the recalled-memory block, the expansion of a reference and the hints for an image go; text that another plugin adds cannot be told from his.
- **The end of a background process leaves one line; a watch match and a heartbeat leave none.** They open the same way but the process still runs.
- **A batch of ends is one line with the worst outcome.** A failure names its code; else any unknown code says only that they ended.

## I2 · desktop 9

- **The composer keeps its height while its field is measured.** Otherwise the conversation grows for that instant, and the browser scrolls it back.
- **A bot's picture is drawn in a rounded square with the squircle's corners, whatever its shape.** The shape belongs to the drawn face; its outline would mangle an avatar.
- **In his words, an address in backticks stays code, and the sentence's punctuation is not part of an address.** His words are not markdown, so the desktop finds the addresses itself.

## I3 · Android 10

- **A bot's `face.image` renders cover-fit and centred in a rounded square of the face's full size (using the squircle corner ratio `11/40`, independent of `face.shape`), falling back safely to `paths` or shape if decoding fails; `http`/`https` linkification lives in `formatInlineMarkdown`.** Preserves real avatar pictures without mangling them to fallback shapes and gives user bubbles and replies identical monochrome links.

## I1 · core 8, opening a conversation is fast

- **An opened conversation shows its newest 40 rows first, read beside the resume, then starts with its newest 200 as before.** The first view waits for one read.
- **A conversation that is held is read again from its end (40 rows), and in full only when that end does not reach what is held.**
- **`load_older` is a new intent: before it nothing above the newest 200 rows could be reached.** The view model does not say whether there is more; a call with nothing older does nothing.
- **Rows that are held stay held when newer pages are read**, so what the gateway deletes above its newest page shows until the core restarts.
- **Sends behind a voice note wait in a line per conversation.** A typed one returns at once, so a shell never blocks on it; it shows when the note is in or refused. A `createSession` for a place whose note is still out is the same draft.

## I2 · desktop 10

- **Patches reach the screen once a frame; the state takes each at once.** A history that loads after its conversation is one patch per item, and drawing for each of 600 took over a second.

## I2 · desktop 11

- **A sent voice note is a row of the shell until its message is there.** It gives way to a new voice message of the same length, or, once the core has answered, to what else became of it (a queued message, the receipt of an answer): the app's IPC does not keep the order of a push and an answer. Text he had typed and not sent stays in the field.
- **A new-session draft makes one session.** While its first note is on its way he can write and record, and both can be sent once the session is there; what he typed, is recording or was refused goes with the draft into the session.

## I2 · desktop 12

- **The transcript holds his place itself when older rows come, not the list library.** In WebKit the library waits for the wheel to rest and draws other rows until then.
- **Older rows are asked for once per first row.** Nothing tells the shell that a read failed, so the loading line stays until he leaves the conversation or the connection drops.

## I3 · Android 11

- **Shell-owned pending voice notes live in `OrtziState.pendingVoiceNotes` keyed by target and settle in the same `conversationChanged` frame as the core's matching `voiceSeconds` item.** Keeps pending and failed rows visible across navigation without blocking the composer or flashing duplicate rows.

## I1 · core 9, a page in one patch, older messages, the first unread

- **The first page of a conversation arrives as its opening snapshot**; each later page is one `itemsInserted`, a single new item stays `itemAdded`.
- **The desktop UI got the two new change cases (and `hasOlder` in one test), so that it still type-checks.**
- **What he sends behind a voice note shows at once, after what is shown, and keeps its id.** The note comes in above it when it arrives.
- **"Seen" rests on the gateway's read mark** (`session.mutate` sidebar writes it, the list and the session give it), which replaces "unread is held in memory". A session that was never marked is remembered by the core only.
- **A turn that ends in an open conversation writes the mark**, so that an app that is quit without closing it does not come back unread.
- **A reply that he saw begin counts as seen**, so a conversation left in the middle of a reply can be unread with no first new item.
- **A bot chat's read mark is asked only for a reason** (connect, a new message, a turn end, a mark of this device) and after the roster; a read elsewhere with no new message shows at the next connect.

## I3 · Android 12

- **Incoming conversation patches coalesce in `OrtziState` and flush at most once per `Choreographer` frame through `PatchApplier.applyBatch`.** Avoids copying the full item list or recomposing per patch during bursts and streaming.
- **Pre-parsed markdown blocks and inline `AnnotatedString`s live in bounded pure-Kotlin LRU caches (`256` entries), and elapsed-time tickers live inside `StatusLineRow` and `RequestCard`.** Keeps scrolling, recycling, and streaming free of redundant markdown parsing and full-screen timer recompositions.
- **Opening with `firstNewItemId` hides the `LazyColumn` via `graphicsLayer { alpha = 0f }` for the 1–2 layout frames needed to align the unread reply's top edge to the viewport top (or stay at the newest message if already within the last screen).** Eliminates any visible jump on open while keeping variable-height rows pixel-aligned.

## I1 · core 10, messages between bots and renaming a session

- **A message of another bot is known by the gateway's own signature line** (`Message from 🤖 name (@handle): …`, or the older `[Message from agent 'name']`), and `from` is the name in it; a line that he typed without those forms stays his.
- **The gateway's `[no reply needed]` mark is not part of the message.**
- **The core words a refused rename itself**, because the gateway answers only "internal error"; it also refuses a name over 100 characters, the gateway's limit.

## I2 · desktop 13

- **Rename is offered on the sessions column and the header title only.** The desktop has no home screen, and the Needs-you rows show the request, not the title.
- **"Archive" stays in the menu of a session that cannot be archived** and says why, as the key `E` does.
- **Opening a message from another bot leaves the newest message** when the message is long, so that the line stays under his pointer. In a chat shorter than the view, the rows rise as the block grows.

## I1 · core 11

- **A delivery to another bot that brought no answer is one quiet line, `No reply from <bot>`:** the official app shows its delivery card, Ortzi has no such item. An output that the gateway cut stays the line of a background process.
- **"Replied to" is worked out from the loaded rows, and a `message_agent` call counts as sent:** a stored tool row carries no result, so a failed send also leaves the line out.
- **`createSession` waits for the new session as long as the core gives any gateway call (30 s), not 4 s:** giving up sooner left a session on the gateway and lost the first message. Once it has the id it does not also wait for the submission: a refused one shows as not sent in the conversation.

## I3 · Android 13

- **Session rename lives in the existing long-press `RowMenuSheet` alongside Open, Mark unread and Archive, and opens a monochrome `Dialog` with the current title pre-selected.** Keeps row actions in one sheet on the phone without adding a second menu style, and never offers Rename on a bot chat.
- **The rename dialog keeps its "Rename" button enabled on empty input so the core's refusal reason (`"A session needs a name"`) surfaces in the snackbar.** Keeps validation in the core and matches archive refusal feedback.
- **A peer message toggle row uses a centred 48 dp target with an animated right-to-down chevron (`180 ms`) and expands into a full-width `--sunk` (`14 dp` radius) markdown block.** Matches `docs/design.md` touch-target and monochrome surface tokens while clearly separating peer messages from user bubbles.

## I1 · core 12

- **A project that the gateway made from a folder shows only with a session in it; one he made shows also when empty.** An archived session is no activity of a bot.
- **A project shows under the bot that declares it:** gateway 1.1.2 can list more agents for a project, and Ortzi does not show it under them.
- **The tasks of a chat are `process.list` and `subagent.list`, read on open, when a tool, turn or sub-agent ends, and every 5 s while an open chat has one:** the official app does the same, because the gateway says nothing when a process ends by itself. A failed sub-agent is not a task.
- **A bot's name is its title, else its profile's display name, else `Hermes` or the profile's name with capitals,** the order of the official apps and of the gateway's message signature. A name that a client of theirs keeps only for itself is not on the gateway.

## I0 · drift 1

- **What Ortzi uses is read from `core/src/gateway/wire.rs`** (`Method::name` and `Event::signal`), so there is no second list; the check fails loudly if the file changes shape.
- **A method or event counts as used by its name**, so any change of its shape, an added optional field too, gives "changed and used"; the field lines say whether it matters.
- **A release is a `vN.N.N` tag, the highest number winning**; upstream's older date tags are left out.
- **The scheduled run adds the core's live suite to the contract diff, within 20 minutes; the desktop suite stays local** (it needs the Tauri libraries and a browser).
- **The weekly run is red only for a release with no committed result in `docs/drift/`**, so that it does not stay red while the gateway stays behind; a committed "a fix first" passes too, because somebody has seen it.

## I3 · Android 14

- **All waiting or gateway-bound core calls (`createSession`, `send`, `renameSession`, `loadOlder`, approvals/questions, queue/stop, archive/restore, model/effort, unread/read, open/close, gateway connect/close) run off the main thread on one single-threaded FIFO worker (`CoreCommandWorker`), while voice-note sends run on a second FIFO worker.** Preserves strict call order (two sends reach the core in order) and prevents slow 30–56 s gateway calls from causing ANRs without letting a transcribing voice note stall other conversations.
- **Debug builds turn on `StrictMode` thread policy (`detectCustomSlowCalls`, `detectNetwork`, `detectDiskReads`, `detectDiskWrites`, `penaltyLog`) in `OrtziApp.onCreate`, and startup voice-file cleanup runs on the worker.** Flags accidental main-thread slow/disk/network calls during testing without crashing release builds.

## Desktop 14: no call that waits on the main thread

- **The core takes a call in two parts, `Call::begin`: what decides the order happens at once, and the wait is handed back to run elsewhere.** An app that only moved a whole call to another thread could let what was sent second overtake what was sent first. It covers a voice note, a new session and a rename; the other calls are done in the first part.
- **The desktop app has one command for calls, `core_call`, which begins on the main thread and answers from another one only when there is something to wait for.** This replaces the separate voice command.
- **While a session is being made, the send control shows the working mark, greyed, and the field still takes text.** The mocks have no such state.

## I1 · core 13

- **`none` is an effort level: it turns thinking off.** It is offered unless the gateway says that the model cannot; `persistent` only where the gateway offers it.
- **A new session starts at high effort, or the nearest level below that the model offers.** A level chosen for a model with no effort setting is dropped.
- **A message with files sent during a turn waits in the queue, and one cannot answer a question.** A steer and an answer are text only on the gateway.
- **At most 10 files, 25 MiB a picture and 128 MiB a message.** The gateway has no limit of its own for a message.
- **A picture of his has a data URL up to 8 MiB, asked for once.** A read that failed because the gateway was away is asked again. Audio, video and HEIC go as documents.
- **A queued message with files and no text shows the names of the files.**
- **The dev bridge takes requests of up to 192 MiB.**
- **`models` takes a bot or a conversation.** One list for all bots offered him what a bot could not use.
- **The model list follows the composer menu of the official app where it can be read from the gateway.** What he hid, starred or added in that app is stored in the app itself, so Ortzi cannot see it.
- **Providers keep the order of the gateway, not the app's own "Nous first, then by name".**
- **The effort and price of a model that two bots list are those of the first.**

## I3 · Android 15

- **Pinned bot ids persist as a newline-delimited ordered string in `ortzi_ui_state` `SharedPreferences` and are pushed via `setPinnedBots` on connect, demo start, and every toggle.** Preserves the exact order in which bots were pinned (unlike `StringSet`) and keeps the core as the single ordering authority.
- **Running tasks expand upward inside a `--sunk` tray above the composer (and above `QueueTray` when queued messages also exist), with its own 1-second elapsed timer.** Keeps the transcript strictly above the tray, keeps the toggle button anchored under the thumb, and avoids recomposing the transcript each second.
- **Text selection wraps each user text bubble and `MarkdownReply` (replies, code blocks, opened peer blocks) in per-message `SelectionContainer`s rather than wrapping the whole `LazyColumn`.** Works safely with `LazyColumn` recycling while preserving tap-to-open links, timestamp taps, voice bubbles, and peer toggles.
- **`Tokens.kt` defines `OrtziRoundness.Ui` (30) and `OrtziRoundness.Chat` (100) with `AlloChatFontFamily`, applied only to user message text, voice transcripts, and `MarkdownReply` (replies and opened peer blocks).** Keeps all chrome, headers, receipts, composer, and mono code at `ROND` 30 / mono without hardcoding axis numbers in components.

## Desktop 15: empty projects, pinned bots, running tasks

- **An empty project's header keeps its count, "0", and a bot with only empty projects has a sessions column.** Else there would be nowhere to start the first session from the column.
- **In the rail the pin glyph is on the hover card, not on the face.** The corners of a face carry the two marks.
- **The core is told the pins after each connect, so the roster can show for a moment without them.** The list is the screen's, and the order is the core's.
- **The tasks line stays on the composer's edge, its list opens above it, and the queue tray stays above both.** The line does not move under the pointer that opened it.
- **Buttons, and the times that show on hover, cannot be selected.** A selection over several messages takes what was said, not what was hidden.

## Desktop 16: attached files

- **The app window leaves drops to the page (`dragDropEnabled: false`).** One code path for the browser and the app, and no file path crosses into the UI.
- **A file is read in a worker as soon as it is added, and Send waits for it.** A refusal by size comes before any read.
- **Voice notes and files wait on one list of sent things.** One place holds pending, refused, "Try again" and "Discard".
- **A pending message with files gives way to the message with the same text and number of files.** The contract gives a sent message no id to match.
- **With files there is no Queue button: the send button is the queue during a turn.** The queue call takes no files, and the core queues a send by itself.
- **While he edits a queued message the files wait underneath, as the draft does.** The queue call takes no files.
- **A level of effort outside Low, Medium and High shows by name in the chip and beside "Effort" in the picker, with no button pressed.** The new selector is another task.

## Desktop 17: a new chat starts with a sentence

- **The draft's header keeps the title "New session"; only the chip goes.** Nothing else about the draft changes.
- **The sentence stays in the middle while a first message is on its way or was refused, without its grey line.** The place can still be changed, as with the chip.
- **A voice note moves with the text and the files.** It belongs to the draft as they do.
- **A bot row says how many projects the bot has, as on the mock; a menu under a word is never taller than the room below the word.** It scrolls instead of covering the word.
- **`docs/design.md` now describes the sentence where it described the chip; the Android app is unchanged and still has the chip.** Its task is not this one.
- **The window buttons are at x 10, y 18, inside the 72 px rail; a 38 px strip under them stays while the bots scroll.** The mock has no numbers for it, and only a Mac shows where they land.
- **A screen with no header (Connect, the empty start) has an unseen 38 px strip to drag by.** The window has no title bar to take its place.
- **The window permissions are granted on macOS only, in a capability of their own.** No other system needs them.

## I0 release 1: releases from a tag, updates on the Mac

- **The updater is a cargo feature, `updater`, that only the release build turns on.** A hand-made build has no updater, no menu item and no "What's new".
- **The notes of the panel come inside `latest.json`, a copy of the new `changelog.json`.** One file is fetched, and the two cannot differ.
- **A phone release is never "Latest" on GitHub.** The Mac app reads its update from the latest release.
- **In the rail the line is a small arrow with the words as its name and hover text.** 72 px cannot hold the words.
- **While there is an update the foot of the bots column stays in sight over a long list.** At the end of the scroll he would not see it.
- **A queued message counts as not sent.** The core keeps the queue in memory, and a restart loses it.
- **"What's new" at the first start compares with the last version that ran; a first install shows nothing.** It has nothing to be new against.
- **The phone's release APK is not minified.** The debug build is not either, and UniFFI and JNA would need keep rules.

## I3 · Android 16

- **Voice notes and attached-file sends share one `PendingSend` list, off-main-thread worker (`voiceWorker`), and settlement path in `OrtziState` (`PendingSendPayload.Voice` / `PendingSendPayload.Files`).** Avoids a second pending-send mechanism and keeps pending/refused/retry/discard behaviour identical across chats and drafts.
- **Attachments use `ActivityResultContracts.OpenMultipleDocuments` (`*/*`) and `ACTION_SEND` / `ACTION_SEND_MULTIPLE` on `MainActivity` (`singleTop`, without overwriting `activity.intent`), checking size via `OpenableColumns.SIZE` / `AssetFileDescriptor.length` off the main thread before opening any stream.** Requires no extra storage permission, refuses `> 64 MiB` files without reading bytes, and prevents stale share intents on rotation.
- **Composer thumbnails (`56 dp` inside a `68 dp` box with a `48 dp` remove target) and file chips (`56 dp` sunk rounded chips) align along their bottom edge above the text field; transcript pictures cap at `240 dp` wide (`320 dp` tall, `120 dp` min width for tiny graphics) preserving real proportions with `20 dp` corners.** Matches monochrome design tokens and touch targets without distorting small or portrait pictures.
- **Keyboard image paste is left out for now because `ComposerBox` uses value-based `BasicTextField`, whereas Compose's `Modifier.contentReceiver` requires migrating the field to `TextFieldState`.** Avoids an invasive composer text-input rewrite for this round.
- **Wider `Effort` levels (`Off`, `Minimal`, `Extra high`, `Max`, `Ultra`, `Persistent`) render by name in `Formatting.effortLabel` and in a quiet `"Current: <name>"` line above the existing three-segment control in `ModelSheet`.** Keeps the existing control untouched until the new effort selector task.

## I3 · Android 17

- **Home's top-bar `"+"` opens the sentence draft directly on the first recent place (`places("").recent.firstOrNull()`, falling back to `places.all` then the first roster bot), replacing the phone `PlaceSheet`.** Matches the new sentence-first draft flow with no extra picker step.
- **The draft sentence uses a `FlowRow` with `48 dp` minimum-height selector buttons and `"."` bound to the project button, opening monochrome `ModalBottomSheet`s (`Bots` and `Projects of <bot>` with `No project` last) while filtering out any null-id project group from counts and rows.** Keeps natural wrapping, TalkBack labels, and clean touch targets without an orphaned period.

## I3 · Android 18

- **Stopping a running task runs off the main thread on `CoreCommandWorker`, tracking pending (`"Stopping…"`) and refusal state per `(conversationId, taskId)` until `tasksChanged` removes the task.** Keeps the main thread responsive and clears stale per-row errors automatically.
- **In-app updates are gated by `BuildConfig.SELF_UPDATE_ENABLED` (`true` in release, `false` in debug) with the GitHub releases endpoint in `BuildConfig.RELEASES_URL` and a pure-Kotlin JSON parser.** Keeps URLs out of Kotlin source, hides update UI in debug builds, and lets JVM tests run without Android `org.json` stubs.
- **`"What's new"` (all builds) and `"Check for updates"` (release builds only) live in `GatewaySheet` (Settings) rather than adding a new button to Home's top bar.** Keeps Home chrome minimal while surfacing manual update checks and changelog history.
- **Release APKs download to `cacheDir/updates/` and launch Android's package installer via a scoped `FileProvider` (`${applicationId}.fileprovider`) and `ACTION_VIEW` with `REQUEST_INSTALL_PACKAGES`.** Needs no storage permission, never installs without a tap, and leaves signature verification to Android.
- **Transcript time reveal listens on `PointerEventPass.Main` with a 24 dp left-edge guard, yielding to vertical scrolling and any horizontally-scrollable child (e.g. code blocks), translating rows via `graphicsLayer` with exponential resistance (`M * (1 - exp(-pull / M))`, `M = 64 dp`) and sliding back in `200 ms`; TalkBack reads each message's time via `stateDescription`.** Avoids fighting system back, vertical scrolling, code blocks, links, or text selection while avoiding per-frame recomposition.
- **Voice level polling runs off the main thread on `ortzi-voice-level-worker` every `125 ms` (priming `MediaRecorder.maxAmplitude` right after `start()`, locking against `stop()`/`cancel()`, widening the dB floor to `-58 dB`, and drawing 30 dp calm grey bars with `3 dp` silence bars).** Fixes main-thread polling, unprimed first-call zero reads, and overly clipped low speech levels.

## I3 · Android 19

- **A recording bar's height is the square root of the recorder's peak.** The decibel scale drew speech from soft to loud between half and full height; a root needs no guess about a phone's microphone gain. The recorder and the file are unchanged.
- **The sound tests use the windowed emulator, drawing off screen.** The `-no-window` binary could not open the host's PulseAudio on PipeWire.

## I1 · core 14: stopping a task, the finder, silent replies

- **`stopTask` of a task that is gone succeeds.** What he wanted is true.
- **A sub-agent has `canStop` true until the gateway refuses once.** The gateway lists no word on who may stop it.
- **The finder matches a row's title, place and preview as separate texts, and `places` ranks by the same rule.** A chain across two of them would be chance. The model search is as before.
- **A silent reply is judged per stored row, or per stretch of the live reply.** A marker row of the gateway's own after a real reply then adds nothing.
- **A reply with words and a closing marker line is silent, as the brief says.** The gateway's own chats show the words.
- **The bracketed-prefix and damaged-marker forms of scheduled jobs are not taken.** Ortzi lists no scheduled sessions.
- **The gateway's unread mark is dropped when only markers are newer than the read time.** For that the unread sessions are read at the first listing.

## I1 · core 15: the models that he keeps

- **A model with no remembered effort takes the conversation's, else the offered level fewest steps of the scale away, the lower of two.** The lower one costs less.
- **A model that only did errands is not one that he used.** The gateway lists title and compression models with tokens and no average per session; the first list leaves them out.
- **`createSession` remembers an effort only with a `modelId` beside it,** and only once the session is made: a model that the gateway refuses leaves nothing behind.
- **`setModelPrefs` with nothing stored changes nothing,** so the fixture keeps its own list and remembered effort.
- **A choice of effort made during a turn also replaces the effort of the model change that is held,** so the older one cannot come back when both are sent again.

## I2 desktop 20: the model and effort selector

- **The effort labels stay the app's** ("Extra high", not the mock's "X-high"), so one level has one name everywhere.
- **The popover has one size, 340 by 420,** also while it loads or finds nothing; nine levels wrap onto a second row.
- **A draft's short list is cut in the shell** (`all: true`, then kept or in use): the core has no conversation to keep the draft's model in.
- **`⇧⌘M` a second time closes the popover,** as a second press on the chip does.
- **`main` is merged into this branch,** beyond the core branch that it stands on: the keymap of desktop 18 replaced the shortcut table that the selector's key was in.
- **The pointer does not move the highlight;** only the keys and the search do, so the strip does not change on the way to it.
- **The grey refusal line goes when the popover opens again.**
- **The demo and a gateway share the stored model prefs,** as they share the pinned bots.

## I2 desktop 18: keyboard first, the finder, stop a task

- **Typing with nothing focused writes in the composer only in a new session.** Everywhere else a letter is a command.
- **A filter with text in it clears on Esc before it is left.** The text is the layer of that field.
- **In the composer Esc leaves the field before it cancels the edit of a queued message.** A field is left first.
- **Alt+N and Alt+Shift+N stay.** The browser owns ⌘N.
- **⌘1 to ⌘9 open bots.** The map has nine; before it was eight.
- **A command from the finder runs where he was before the finder, with the focus back there.** The row's commands then act on the open chat or the shown bot.
- **The finder's commands are those that can be done when it opens.** A command that would do nothing is not offered.
- **"Stopping…" stays until the task leaves or the gateway refuses.** An answer alone does not say that it ended.
- **A focused task that ends passes its focus to the row beside it.** The focus must show.
- **The test of the picker's scope gives one bot a model of its own at the wire.** The fixture offers every model to every bot.

## I2 desktop 19: the finder puts the latest active first

- **Every row under "More" follows the new order,** also one that is not an archived session: it is one list with one rule.
- **In the fixture "Gift ideas" is ten minutes old instead of three hours.** So "Recent" shows more than one bot.

## I1 · core 15: the models that he keeps

- **A model with no remembered effort takes the conversation's, else the offered level fewest steps of the scale away, the lower of two.** The lower one costs less.
- **A model that only did errands is not one that he used.** The gateway lists title and compression models with tokens and no average per session; the first list leaves them out.
- **`createSession` remembers an effort only with a `modelId` beside it,** and only once the session is made: a model that the gateway refuses leaves nothing behind.
- **`setModelPrefs` with nothing stored changes nothing,** so the fixture keeps its own list and remembered effort.
- **A choice of effort made during a turn also replaces the effort of the model change that is held,** so the older one cannot come back when both are sent again.
- **A pick that the gateway takes to another provider shows that provider, with no notice.** The selector must not show a provider that is not in use.
- **A pick of the model that runs sends no model change.** Asking again can move the session to another provider of the same model id.
- **The demo's model preferences are not stored on the phone,** so its made-up models never replace his.

## I3 · Android 20: the model and effort selector

- **The demo's model preferences are now stored on the phone, under a key of their own.** This replaces the last line of core 15: the brief asks that a model taken off the fixture's list stay off after a restart, and his own list is still never touched.
- **The strip uses short labels ("X-high") and scrolls sideways,** with a fade at the side that has more. Nine levels do not fit 360 dp; five do, with no scroll.
- **The check is at the left of the name,** so that the right side holds only the remembered effort.
- **"Edit list" hides the effort strip.** That screen is about the list.
- **A refusal is one grey line in the sheet and above the composer's text field, for five seconds.** A tap on a model closes the sheet, so the sheet alone would not show it.
- **The rig test adds a second model to a rig profile through `/api/config/raw` and puts the config back.** A stock rig offers one model, and `tools/` is not Android's.

## I1 · core 16: an old answer does not undo a newer choice

- **The changes of one conversation are sent one at a time.** Sent together, the gateway could take a level before the model chosen ahead of it, and the model's change overwrote it.
- **Age is told by time, not by the gateway's revision:** a listing carries no revision, so what was asked or heard before the answer to his last choice says nothing of the model or the effort.
- **A refused model or level shows no reason.** No view model or listener carries a notice for it, and a new one needs both shells.
- **A level stays remembered when the gateway refuses it.** He chose it for that model, and it is offered again with it.

## I1 · core 17: the loose ends of the model selector

This replaces the last two points of core 16.

- **A choice not taken is a field of the composer view, `composer.refused`,** so no shell needs a new listener. The first sentence stands until his next choice or message; the refusal of a choice that he has replaced is not said.
- **A level is remembered when the gateway takes it, for the model that runs then.** After a refused model, a level that the old model takes is remembered for the old one. During a turn, a level for a model that does not run yet is remembered when it is sent again with the next message.
- **Everything that makes or changes a message waits behind a change of the model or effort** (`send`, `queue`, `editQueued`, `removeQueued`), so no message overtakes a pick.
- **The fixture refuses one model, "Nova Lite 2",** so a shell can draw a refusal.
- **A draft's row of the model in use draws the draft's level on the desktop.** The phone's row is left as it is: its selector is being drawn again.
- **On the phone the refusal line above the text field has two lines,** because the reason is at the end. The core's sentence stays until the core clears it; a refusal of the call itself still goes after five seconds.

## I3 · Android 22: two selectors on the phone

- **The effort chip is measured before the model chip,** so a long name is cut and the level is never pushed out; the model chip keeps 48 dp at any text size.
- **A model with no name yet reads "Model",** so that the chip that opens the list is still there.
- **While the models are not listed the effort chip shows the level, and its sheet says "Loading models…".** Nothing says yet that the model has none.
- **The effort sheet closes by itself when the model in use changes to one with no effort setting.**
- **The model sheet keeps its refusal line,** for a refusal that arrives after he has opened it again.
- **The chip shows the level that the core sends.** In a chat a model with no remembered level keeps the chat's level, or the nearest one; the phone does not put the model's starting level in its place.
- **The rig test of the effort keeps its old name,** because the `justfile` runs it by name.
- **A draft's row of the model in use shows the draft's level on the phone too,** which replaces the point of core 17 that leaves the phone's row as it is.

## I2 · desktop 21: a model chip and an effort chip

- **The effort chip shows the core's level,** so a chat that takes a model with no remembered level keeps its own or the nearest one, and only a draft takes the model's usual level. The core does not change.
- **There is no effort chip until the list of models has said the model's levels,** so none in a draft that has no model yet.
- **A model chip with no model to name reads "Model".**
- **The levels are a menu,** so no letter behind them acts as a command (`a` would allow a request). Tab closes it, and `⇧⌘M` and `⇧⌘E` swap one popover for the other.
- **The level in use can be taken again,** which sends it again and so remembers it for the model.
- **A chat names its model in use when it asks for the models,** so a model that its bot no longer offers still has its levels.
- **The command "Model and effort" is now "Change the model",** next to "Change the effort".

## I3 · Android 21: the level from the microphone signal

- **The note is recorded with `AudioRecord` and encoded by the app, and each bar is a peak of the PCM.** On the owner's phone the bars stayed flat with `MediaRecorder`; one loop that reads, measures and encodes cannot record sound without a level. The file is the same kind as before.
- **`MediaRecorder` takes over when the first 100 ms cannot be read and encoded within 2 s.**
- **A microphone that fails a read, or gives nothing but zeros for 1.5 s, is closed and opened again in the same note.** An input can stay broken like that until it is reopened; the emulator's does. A microphone that is really muted is reopened after 1.5, 3, 6 and then every 8 s, and the note loses a fraction of a second of silence each time.
- **A poll draws the loudest stretch since the last one.** Stretches are 100 ms and polls 125 ms, so no peak is dropped and the screen's rhythm stays.
- **The counts in "Last recording" are stretches, so "taken" and "on screen" can be compared.** A recording ends with up to two that the screen never asked for.

## I1 · core 18: a guarded change asks him, and a fallback says why

Facts from rigs, 1.0.5 and 1.1.2:

- **The gateway keeps a session's model and level.** Both outlive leaving the session and a gateway restart when set by `session.mutate`; a model also when set at `session.create`.
- **A guarded model change writes nothing and still answers with success:** `status: "confirmation_required"` and a `confirm` token, which a second `session.mutate` sends back in its payload. Seen for a model with data-training terms and for a session over the context threshold. `session.create` asks nothing.
- **`session.list` names the model that ran the last turn, `session.resume` the model that the session holds.** They differ after the gateway's `fallback_providers` took a turn. The notice of a fallback comes live only; the history does not keep it.

Choices:

- **The question shows the gateway's sentence without its `!!!` banner marks and blank lines.**
- **A question that he left does not come back by itself,** when the gateway asks again about the same model. A change from another device does not remove it.
- **The fallback is the grey line of the composer,** as there is no notice in the history. It gives the reason only from the live notice. Later, as after a restart of the app, it says "… answered in place of …", and claims no failure.
- **The selector shows the model that ran.** To pick the held model then sends nothing, and the line stays.
- **A pick that the gateway asked about is not sent again after its turn,** and an ask that passes his yes is dropped. A yes that the gateway finds stale is asked again: the core never repeats it for him.
- **While a question is open the shells show no fallback line,** and a long sentence of the gateway scrolls in its own room, so that the composer stays usable and all of it can be read before "Use it".
