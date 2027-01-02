# Ortzi · architecture

The decisions here come from `product.md`. The facts come from research notes written on 2026-12-28, which are kept outside this repository. **Nothing in the research was run over a live WebSocket.** The verdicts come from source, docs and the gateway's OpenRPC file, so the first increments must prove them (`plan.md`).

## Parts

```
 android (Compose) ──UniFFI──┐
                             ├─ core (Rust) ── WebSocket + REST ──▶ Hermes gateway (stock)
 desktop (Tauri, web UI) ────┤                                          │
 cli ────────────────────────┘                                          │ hooks.outbound (HTTP, signed)
                                                                        ▼
                                    daemon (Rust, on the core) ── Web Push ──▶ relay ── FCM ──▶ phone
```

- **core:** a typed client for the gateway, the session and replay state machine, a local cache, and the view models that the shells draw. All rules live here, so both apps behave the same. The cache is the last roster, in the app's private folder (the phone: `noBackupFilesDir`; the Mac: the app's data folder): what the list of bots needs, never a message or a credential (`seam.md`, "The kept roster").
- **cli:** the core in a terminal, with JSON output. Agents test the product through it, with no UI.
- **android:** a thin Compose shell on the core through UniFFI.
- **desktop:** a web UI in a Tauri shell, with the core linked as a crate.
- **daemon:** a small service next to the gateway. It receives the gateway's outbound hooks, reads the gateway like any client, applies the notification rules and sends the push.
- **relay:** a stateless forwarder from Web Push to FCM. Ortzi builds its own after the review of the proof of concept (`plan.md`, increment 7).

A proposed layout for the repository. The PM may change it and records why:

```
core/  cli/  daemon/  desktop/  android/
contract/   the pinned OpenRPC file, its hash and the diff tool
fixtures/   recorded wire traffic
tools/rig/  throwaway gateways for tests
docs/
```

## The seam between core and shells

- The core gives each shell **view models**: the roster (Needs you, bots, projects, sessions, marks, the quota of the AI providers), one conversation (bubbles, status line, queue tray, request card, composer state), the finder results, the places and the models.
- A shell draws view models and sends intents: open, send, steer, queue, stop, answer, archive, new session, set model. A shell holds no protocol logic and no ordering logic.
- Define this seam first, with a **fixture core** that serves the mock's sample data through it. Then both shells start on day one, before the real core exists.
- The desktop UI must also run in a plain browser, with the core behind a local dev bridge in place of Tauri's IPC. This is how agents check the desktop UI headless on Linux. The build machine has no Xvfb.

## Measured on the rig (2026-12-29)

`docs/rig.md` holds what a real gateway did, on Hermes 1.0.5 and 1.1.2, with the recorded traffic in `fixtures/`. **Where this file or the research disagrees with `docs/rig.md`, `docs/rig.md` wins.** The points that change the build:

- **Another device cannot show a steer while the turn runs.** The steer row reaches the stored transcript only when the turn ends, and no live event carries it. So the device that sends a steer splits the bubble at once, and every other viewer splits it when the turn ends. This is a limit of the stock gateway, and gate 5 of the plan is met only in that form.
- A session that Ortzi creates with `source: "gui"` is stored with `source: "local"`. A list of allowed UI sources must include `local`.
- `session.list` with `scope: "stored"` returned nothing. REST `/api/profiles/sessions` gives the sessions with `cwd` and `workspace`, without the hidden bot chats.
- Order stored rows by `row_id`, never by time. Tool rows have no `row_id`.
- After a reconnect, no live event arrives until the client calls `session.resume`. The text streamed so far comes only from the replay.
- On 1.1.2 a replay merges text chunks: a jump in `seq` is not a gap. Place text by `offset`.
- Approvals and questions arrive as events, also for a client that declared no capabilities.
- A session without a folder lands in an automatic project, not under "no project".
- The gateway refuses connections for a short time after its port opens. A client retries.

## The gateway, as Ortzi uses it

Details and evidence are in the research notes.

- **Transport:** the Webapp WebSocket with the subprotocol `hermes-gateway-v1`, plus REST routes with the same bearer. One connection reads every bot (W1, W13).
- **Sign-in:** brokered PKCE against the gateway's existing password, or a session token. No client id is needed (W13).
- **Bots and bot chats:** `profiles.list`. The bot chat is the profile's canonical session, titled exactly "Bot Chat" (W1).
- **Sessions:** REST `/api/profiles/sessions` or `session.list`. Keep only UI sources (`local`, `desktop`, `gui`, `tui`, `cli`, `acp`): `source` is free text, and messaging platforms use it too (W1).
- **Pages of the sessions listing:** a page of `/api/profiles/sessions` holds 500 rows (`limit`) and `offset` gives the next. The core names the UI sources in `sources=`, or the rows of cron and of the chat platforms would fill the pages, and reads until a page is not full, so that every session is listed. The gateway sends the pinned rows past a page with it, and rows move between two reads: each page begins 50 rows before the end of the last, the first one is read once more when there were several, and each session is kept once.
- **Projects:** `projects.*` and REST `/api/profiles/projects/tree`. Upstream has made no decision to keep them. Put them behind an adapter that degrades to "No project" (W1, section 3d).
- **Working state:** `session.active_list` plus live events. Never use the REST field `is_active`: it is a 300-second guess (W2).
- **Order:** every session event has a `seq`. Reply frames have `turn_id`, `segment` and `offset` (UTF-16 units). Stored rows have a `row_id`, and `message.complete` binds live bubbles to rows (W3).
- **Controls:** `session.interrupt`, `session.redirect` for a steer (`session.steer` when there is nothing to redirect), `prompt.submit` with its queue methods, and `session.mutate` for the model, the effort and the archive (W4).
- **Changes of the roster:** `sessions.changed` and `projects.changed` name the `profiles` that they are of: only their sessions (`/api/profiles/sessions?profile=<bot>`), project trees and statuses are read, and so for a status that the poll sees change. With `full_refresh` (which `projects.changed` always has), with no `profiles`, and on a new connection, all bots are read. The sessions listing is tagged, and one that has not changed is answered 304. `sessions.changed` comes at most every 2 s, and only for rows that differ from those of the last one: a write that is undone within that is never told. The gateway also keeps its list of sessions for 5 s, and can keep one that was read while a write landed, so the reading that follows a notice can still have the old rows. So 6 s after a change, by a write of its own or as a notice told it, the core reads those bots once more.
- **Writes of what a session stores:** the read mark, the pin, the name and the archive go with no `session.resume`, which would build an agent. `session.mutate` names the `runtime_revision` and `runtime_generation` that the list of sessions gave (or a later answer), and a refusal for old numbers says the present ones. They go one at a time. A model and an effort take the session up first.
- **Requests:** approvals and questions arrive as events (`approval.request`, `clarify.request`, `<kind>.settled`), and are answered with `approval.respond` and `clarify.respond`. Tool server connection cards (`manage_connections`) arrive as `connection.request` and `connection.update` events (and `pending_connection` on `session.resume`), and are answered with `connection.respond {owner: {type: "session", session_id}, op_id, result}`; non-MCP, OAuth, display and mixed operations stay `Unsupported` so the official app can answer them. What needs a value of his (`secret`, `sudo`, `vault.unlock_prompt`, `vault.save_login`, `vault.code`) and a set of questions (`clarify`) arrive as JSON-RPC requests with an id `srq-…`. A response frame answers them, `clarify.lock` answers one question of a set, `request.cancel` withdraws them, and `open_requests` of `session.resume` lists those that are open. A request that Ortzi does not know is shown and not answered. Call `client.capabilities {server_requests: true}`, or the gateway withdraws the approvals (W5).
- **New session:** `session.create` with `source: "gui"` and `client: {name: "ortzi", …}`. `gui` adds the `desktop_ui` toolset: answer its requests with `-32601` (W14).
- **Stopping a task:** `process.kill` for a background process, `subagent.interrupt` for a sub-agent. The second answers `found: false` for one that this connection may not stop.
- **Subagents:** `delegate_task` starts them and the turn ends while they run. Their ends come from three sides. `subagent.complete` comes at each end, only to a connection that has the chat attached, with the summary cut to 500 characters. The note in the transcript comes when the whole call is over, or at once for a failure. `subagent.list` holds only those that run. A stored call has the goals and names neither its subagents nor its delegation.
- **Subagents of chats that are not open:** `subagent.roster {profile}`. It is asked with each listing, when a subagent of an attached chat begins or ends (at most once a second), and every 5 seconds only for a bot whose last answer had some. A quiet gateway gets no call on a timer.
- **Steps:** `tool.start` and `tool.complete` carry the call id and the arguments, and the end also how long the call took and `is_error`; neither says when it was. A stored tool row has the arguments and the time of its end only. The gateway runs reads and searches of one answer at once, and commands one after the other.
- **Voice:** REST `/api/audio/transcribe` runs the bot's own speech-to-text (W7).
- **Shared state:** the model, the effort, the busy mode and `show_reasoning` belong to the session, not to the client. Do not change `show_reasoning` to hide noise: it changes every viewer. Hide noise in the client (W6, W14).

## Rules of the core

From the research notes, where each rule has its evidence.

1. One ordered source per region. Settled rows come from the stored transcript in `row_id` order. The running turn is a separate tail, replaced by stored rows at `message.complete`. Never merge by text, with one exception: when events were lost and no full text of what they held is to come (`Turn::needs_rows`), a stored row of the turn stands for a streamed message that reads the same, or, if that message is complete, that the row starts with, one to one and in order, because a streamed message has no row id.
2. Keep `(replay_epoch, seq)` per session. On reconnect, hold live frames until the replay is applied, and apply only a higher `seq`.
3. On `truncated`, `snapshot_required`, an epoch change or a replay gap, drop the tail and take a new snapshot. Assume this on the phone after any long time in the background: the ring holds 512 events.
4. Apply deltas idempotently by `(turn_id, segment, offset)`. `message.interim` and `message.complete` carry the full text and overwrite. After a steer that ended a reply, the bot goes on in the same segment, and that full text is only the part below the steer. A one-shot turn (`finite`) sends no `message.interim`: its offsets run on over the turn, and a `message.delta` with no text ends a message.
5. **An accepted steer is a bubble boundary.** Close the current reply, place the steer, and open a new reply for the next delta. What the rows hold of the reply stays on the side where it was said: a split never drops a message. Never key a bubble by `turn_id` alone: that is the bug of the official apps.
6. The gateway sends no event when a steer is accepted. The sender splits on its own steer result. Any other device splits where the rows of the turn show a message of the user that begins no turn of its own: a row with `display_kind: "steer"`, or, for a redirect that ended a reply, a plain row without `gateway_input_owner`. It reads the rows when it takes the chat up and when the model is asked again (`agent.step`): `docs/decisions/steer-other-device.md`.
7. Queued prompts live in the queue tray. A queued prompt becomes a bubble when its turn starts.
8. A `message.start` with a new `turn_id` always opens a new turn.
9. Working is per session, keyed by the stored id. The bot-chat mark reads the canonical session only.
10. Keep the render path flat: a virtualized list, markdown parsed only for the streaming block, a status store apart from the transcript store, events before polls.
11. A reply that is the gateway's silence marker is no message. The gateway stores it, and streams it outside bot chats, so the core knows its forms (`gateway/response_filters.py`).

12. Subagents show where their call stands. The end of the call says which delegation it started; a history without it matches a note to the earliest call before it with the same goals, and matches again when an older page comes. A subagent that is gone from the list with no word of its end is over: its own last words say how (`session.transcript` with `subagent_id`), else it is `ended`. Nothing is guessed.
13. A step is one call of a tool, matched by its call id, and the words for it are made in `core/src/steps.rs`. The rows say which steps a turn had and in what order; what was seen live adds their times and failures, while the chat is in memory. The steps of a turn come out the same live, after a reconnect, for a client that came in the middle and from the history. Only steps that are new or changed go to the shells.
14. **Take up what is in use, and let go of the rest.** Taking a conversation up is `session.resume`, which builds an agent on the gateway for a session that is not live. A new connection takes up only the open conversations and those in which this device has something under way: a turn that it started or steered and that is not over, or prompts that it still holds for it. A closed one with neither is let go after 10 minutes: not followed, its rows and its pictures out of memory, and opened again with a new snapshot. `session.close` is never called: it ends the session for every client. The events of a session that was let go may still arrive: they change no rows, and a request of it shows in "Needs you" through the listing.
15. **A pause makes no call of its own.** While the app is not in front of him, no timer runs and no event starts a read or a dial. What he asks for still goes out, and what is under way finishes. The shells send `pause()` and `resume()`: see `docs/seam.md`.
16. **A picture is held once and named by its content.** No roster, snapshot or patch carries its bytes: they carry an id, and a size where a place must be held, and a shell asks with `picture(id)`. The core holds it while a bot or a conversation shows it.

## Known gateway defects

- **Duplicated replies after two compactions.** They are in the stored transcript, so every client shows them. The id that would remove them is not on the wire. A narrow rule can hide them: drop an agent message that repeats an earlier one word for word right after a compaction row. Evidence and the probe: the research notes. Two upstream fixes were open on 2026-12-28.
- Ortzi fixes on its side: the steer order and the wrong working state.

## Push

```
gateway ── hooks.outbound ──▶ daemon ── Web Push (encrypted) ──▶ relay ── FCM ──▶ Ortzi on the phone
```

`docs/push.md` is the wire contract of all the parts, and how to set up the daemon.

- `hooks.outbound`, one entry in **each bot profile's** `config.yaml`, posts signed JSON: `on_session_prompt` and `on_session_prompt_settled` for approvals, questions, sudo, keys and the password manager, and `on_session_end` for the end of a turn. Verified on a rig at Hermes 1.1.3 (gate 3): an entry in the top-level `config.yaml` alone sends nothing for the bots' sessions, and no hook carries the text of a reply.
- **The daemon** (`daemon/`, `ortzi-daemon`, on the core) checks the signature, reads the names, the title and the text of a bot chat reply from the gateway with a sign-in of its own (`ortzi_core::Reader`), applies the rules and sends Web Push (RFC 8291 and RFC 8292) to the relay.
- **Rules:** a push for a prompt in any conversation and for a finished reply in a bot chat; none for a reply in a session, a failed or a stopped turn. Quiet while a device is active: a new item is held and rings when the last device goes away. Per bot, the owner can turn off the pushes of its bot chat or of its other sessions. One notification per conversation, replaced or cleared.
- **The relay is Ortzi's own**: a stateless forwarder from Web Push to FCM, with Ortzi's own Firebase project. It sees only ciphertext and stores nothing. Its address comes from configuration, in the app and in the daemon, and is never hard-coded. FCM tokens work only with the Firebase project that the app was built for.
- The apps call the daemon (`/v1/…`) with their gateway token: to register the phone, to say whether they are active and which conversation is open, and to read and change the per-bot settings. The Mac shows its own notifications while Ortzi runs, by the same rules, and gets no push.

## Tests without the owner

- **The rig:** throwaway gateways with their own Hermes checkout, their own `HERMES_HOME`, their own ports and a scripted fake model. The Hermes repository has the pattern: `scripts/desktop_rig/` and `tests/fakes/fake_llm_provider.py`.
- **Never the live gateway.** The owner's own Hermes gateway runs on the build machine: treat it as live. Its install at `~/.hermes/hermes-agent` and every `~/.hermes` profile are the owner's daily system. Tests never read, write or restart them.
- **Fixtures:** record real traffic from the rig once per scenario, and replay it in the core's tests. The OpenRPC file does not describe the whole stream, so the fixtures are the reference.
- **No paid model in tests.** The rig uses the fake model only.

## Drift guard

Hermes ships a stable release every 2.8 days, with no compatibility promise. On 2026-12-28 the live gateway ran v1.0.5 and upstream was at v1.1.2.

- Pin the OpenRPC file of the version that the live gateway runs. Generate the typed client from it.
- The file has limits (from the research notes): the canonical methods sit in non-standard `x-*` arrays, 26 method names exist in two catalogs with different shapes, the version field is a constant, and some events are missing (`approval.request`, `clarify.request`, `*.settled`, `agent.step`). Write those events by hand and prove them with fixtures.
- Gate features on what the gateway reports (`runtime.describe`, `gateway.ready`), because the gateway refuses unknown parameters.
- For each Hermes release: diff the file by content, run the core's suite on a rig at the new version, and only then update the live gateway.

## Speed

- Desktop on macOS: p95 frame time of 16 ms or less while a reply streams into a transcript of 2,000 messages, and first content in less than 700 ms.
- The research ranked GPUI above Tauri for the desktop. The owner chose Tauri. If Tauri misses this gate, the switch to GPUI is his decision.

## Not verified

- That the newest gateway release still returns duplicates after compaction.
- How a session gets its project when it is created.
- Where unread state lives: the gateway keeps a read mark per session, which the core reads and writes, and the core remembers for itself only the sessions that were never marked.
- Sign-in without a browser, and the loopback redirect on Android.
- Whether the live gateway speaks HTTP or HTTPS on the tailnet. Android refuses clear text by default.
