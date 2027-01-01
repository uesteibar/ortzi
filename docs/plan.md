# Ortzi · plan

The goal is a proof of concept that the owner uses daily on his phone and his Mac, with every v1 item of `product.md`. He then approves it or stops the project.

- **Go:** the day the PM session starts. Write the date in the status file.
- **Deadline of stop rule (a):** go plus 14 days. So the first real chat (milestone 1) comes before voice. Push comes after the review.
- An increment is accepted on its **exit gate**, proven by the PM, not on a worker's report.
- Estimates do not exist yet. Measure the first increment, then plan the rest against the deadline.

## Order

```
0 Foundations ─▶ 1 Core ───────────────┐
              ├▶ 2 Desktop (parallel) ─┼─▶ Milestone 1: first real chat ─▶ 5 Voice ─▶ 6 Guard ─▶ Milestone 2: review ─▶ 7 Push
              └▶ 3 Android (parallel) ─┘
```

There is no increment 4: push was increment 4 and is now increment 7, after the review. Increments 1, 2 and 3 run at the same time, one worker each. The shells start on the fixture core and move to the real core as it lands.

## 0 · Foundations

**Outcome:** an agent can build, test and prove a change without the owner and without touching his live Hermes.

1. The repository: git, the GitHub repository, a first commit with the docs and mocks as they are, a `justfile` with `verify` and `worktree <name>`, and CI for the Linux checks.
2. The rig: `just rig up` and `just rig down` start and stop a throwaway gateway (`architecture.md`). Two can run at once.
3. Fixtures, recorded from the rig: a plain turn, a steer during a tool batch, a steer after the last tool batch, a queued message, Stop with a held queue, an approval, a question, a reconnect after more than 512 events, two viewers with a steer from the second, and two compactions.
4. The seam: the view-model types and a fixture core that serves the mock's sample data.
5. The pin: the OpenRPC file of the live version, with its hash and a diff tool.

**Exit gate**
- `just verify` passes in a fresh worktree.
- Two rigs run at once and cannot see each other. After `rig down` no rig process is left.
- No rig process has an open file or a configured path under `~/.hermes`.
- Each fixture replays in a test.

**Not included:** product behaviour.

## 1 · Core and CLI

**Outcome:** every v1 behaviour works from a terminal against a rig gateway, and the order is proven.

1. Connection: sign-in, hello, capabilities, replay, new snapshots.
2. Roster: bots, bot chats, sessions by project, the mark of each conversation, Needs you, archive, read state.
3. Transcript: stored rows and the live tail, the steer split, the queue tray, the noise filter, the status line.
4. Controls: send, steer, queue, stop and resume, model and effort, answers to requests, a new session in a place.
5. The `ortzi` CLI for all of it, with JSON output.

**Exit gate**
- **Gate 1, order:** for steer, queue, reconnect after a long background, and a second device, the bubbles and their order are the same live, after the reconnect and from stored history. Proven on fixtures and on a live rig.
- **Gate 5, second device:** a steer sent from another client splits the bubble on this one.
- **Gate 6, duplicates:** two compactions on a rig at the pinned version and at the newest release. If a message comes back twice, the core has the narrow rule from the research notes. The same check on a copy of one of the owner's real stores needs his approval.
- **Product rule 1:** a bot chat stays idle while a session of that bot works.
- **Gate 2, upgrade drill:** run the suite on a rig at the newest Hermes release, fix what breaks, and record the hours. More than one day means stop rule (b) is at risk: stop and ask the owner.

**Not included:** any UI.

## 2 · Desktop

**Outcome:** the desktop app of `mocks/r3/b/`, on the real core.

1. The shell and the bridge: Tauri, and the browser dev bridge.
2. The rail, list mode, the sessions column, Needs you.
3. The chat: a virtualized transcript, streaming, the status line, steer, queue, stop, requests.
4. The finder, the new-session draft, the place picker, the model picker.
5. Keys, archive, collapsing projects, remembered choices.

**Exit gate**
- Every desktop behaviour of `design.md` works with real mouse and key input against a rig gateway, in the browser bridge and in the app on the Mac.
- Side-by-side pictures of mock and app for each desktop screen of `design.md`.
- **Gate 4, speed on macOS** (`architecture.md`). A miss means stop and ask the owner about GPUI.
- An app bundle that the owner can install.

**Not included:** signing for distribution, auto-update, gating on Linux.

## 3 · Android

**Outcome:** the phone app of `mocks/r3/a/`, on the real core through UniFFI.

1. The bindings and the build, for the phone and for the emulator.
2. Home: the tree, Needs you, collapsing, the "All 41" cap.
3. The chat: transcript, streaming, the status line, steer, queue, stop, requests.
4. The sheets (places, models, long press, steps) and the search.
5. Swipe actions, system Back, the keyboard.

**Exit gate**
- Every phone behaviour of `design.md` works on the emulator with real touch input against a rig gateway.
- Side-by-side pictures of mock and app for each phone screen of `design.md`.
- No target under 48 dp. Back is correct on every screen.
- A debug APK that the owner can install.

**Not included:** a release build, the Play Store.

## Milestone 1 · First real chat

The owner installs both apps and signs in to his live gateway. From then on he uses Ortzi, and his notes become issues.

- The PM prepares the two files, the exact steps and a short list of what works.
- The owner's steps: install on the Mac, install on the phone, sign in.
- Before this, the PM asks for one read-only smoke test against the live gateway: the roster and one transcript.

## 5 · Voice notes

**Outcome:** he records a note, and the bot gets it as text.

1. The recording state on both apps (`design.md`).
2. Transcription through the gateway, then the send.

**Exit gate**
- On the emulator and on the desktop, a recorded sample becomes a sent message.
- A rig may have no speech-to-text. If so, the proof on the live gateway needs the owner's approval.

## 6 · Drift guard and review

**Outcome:** a Hermes upgrade is a routine, and the proof of concept is ready for review.

1. A scheduled check: diff the newest OpenRPC file against the pin, and run the suite on a rig at that version.
2. `docs/upgrade.md`: the steps for a Hermes upgrade.
3. The README and an install document, written from what is true by then.

**Exit gate:** the check ran once against a real new release, and its result is recorded.

## Milestone 2 · Review

The owner uses every v1 item except push on his own devices. The PM gives him the results of the gates (gate 3, hooks, belongs to increment 7 and is not part of this review) and the state of both stop rules. He approves the proof of concept or stops.

After approval, and not before: increment 7.

## 7 · Push, with Ortzi's own relay

Starts only after the owner approves the proof of concept at milestone 2. The owner moved push here on 2026-12-29: it needs setup steps of his, and it is built with Ortzi's own relay from the start, not with a borrowed one.

**Outcome:** the phone rings when a bot waits for him or answers in a bot chat, with the app closed.

1. The relay: a stateless forwarder from Web Push to FCM, with Ortzi's own Firebase project. A fake relay for tests.
2. The daemon: receive and check `hooks.outbound`, read the text, apply the rules, and send Web Push to the relay.
3. The phone: register with the relay and the daemon, decrypt, show the notification, open the right conversation.
4. Stretch: the actions Deny, Allow once and Reply on the notification. Not part of the gate.
5. The Mac: a macOS notification for the same items and rules while Ortzi runs and its window is not active; no push reaches it.

**The rules** (`push.md`, sections 2 and 5):
- **Quiet while he is there.** While any device is active, nothing rings for a new item: it is held. When no device is active any more, every conversation that still has an open item rings once. Closing an item updates or clears the phone's notification at once, active or not.
- **Active** is decided by the core, the same for both apps: the Ortzi window is in front (Mac: focused and not hidden; phone: in the foreground, screen on) and he gave it input in the last 3 minutes. Each app tells the daemon at once on a change, and every 30 seconds while in front; a device silent for 60 seconds is away.
- One notification per conversation, alerting at most once in 2 minutes. Per bot, he can turn off the pushes of its bot chat or of its other sessions.

**Exit gate**
- **Gate 3, hooks:** on a rig, `on_session_prompt` and `on_session_end` reach the daemon, and the daemon gets the text. Met on a rig at Hermes 1.1.3 (`just daemon-rig-test`).
- With the app killed on the emulator, an approval on the rig gives a notification, and a tap opens the conversation with the card.
- The relay address comes from configuration in the app and in the daemon.

**The owner's steps**
- Create a Firebase project for Ortzi, and give the PM the path of its `google-services.json`.
- Decide where the relay runs. The PM proposes the smallest option with its cost.
- Approve the `hooks.outbound` change in his live gateway's configuration, and the daemon as a service next to it. The PM sends the exact change.

**Not included:** push on the desktop while the app is closed.

## the owner's steps, all in one place

- Milestone 1: install on the Mac and the phone, sign in, and approve the read-only smoke test first.
- Increment 7, after the review: a Firebase project for Ortzi, where the relay runs, the hook in the live gateway, the daemon service.
- Any install of tools on his Mac.
- A switch to GPUI, if gate 4 fails.

Schedule the work so that a pending step of his blocks as little as possible.
