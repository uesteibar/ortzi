# The rig

A rig is a throwaway Hermes gateway on loopback: its own checkout of upstream Hermes, its own
virtual environment, its own `HERMES_HOME` and a scripted fake model. It never touches the live
Hermes and calls no model service. Shared downloads (`src/`, `venvs/`, `tools/`, `cache/` and
their locks) live in the main checkout's `.rig/` (falling back to the tree's own `.rig/` outside
a Git checkout); `homes/` and per-rig locks stay in each worktree's `.rig/`, which Git ignores,
so two worktrees can use the same rig name without colliding.

## Use it

It needs Linux, `just`, `git` and `/usr/bin/python3`. The first `rig-up` of a ref needs the network
to clone Hermes and install its locked dependencies.

```sh
just -f tools/rig/rig.just rig-up <name> [ref]      # start; prints one JSON line
just -f tools/rig/rig.just rig-up <name> [ref] password   # start with a username and a password
just -f tools/rig/rig.just rig-smoke <name> [a b …] # run the scenarios, all by default
just -f tools/rig/rig.just rig-long <name> [turns] [title] # a long conversation; prints its id
just -f tools/rig/rig.just rig-status               # one line per rig
just -f tools/rig/rig.just rig-restart <name>       # the processes again, on the same home
just -f tools/rig/rig.just rig-plans <name>         # made-up AI providers with a quota, and a restart
just -f tools/rig/rig.just rig-down <name>          # stop what rig-up started
just -f tools/rig/rig.just rig-prove                # two rigs share nothing
```

Once the root `justfile` imports `rig.just`, drop the `-f tools/rig/rig.just`.

- `ref` is a tag or a commit. The default is `2973acab88a1` (1.1.3), the latest stable release.
  It is a constant in `tools/rig/rig.py`; the rig does not look at the live install.
- Rig tests run on the default only. Do not repeat a suite on a second version.
- `just drift [ref]` runs the live suites on rigs at a newer release and compares its contract with the pin: `docs/upgrade.md`.
- The JSON line holds `name`, `ref`, `sha`, `version`, `http_url`, `ws_url`, `auth`, `home` and
  `pids`. It is also in `.rig/homes/<name>/rig.json`.
- Sign in with the rig's own session token: `?token=<token>` on the WebSocket (subprotocol
  `hermes-gateway-v1`), `Authorization: Bearer <token>` on REST.
- A password rig takes no session token. Its `auth` is `type: "password"` with `username` and
  `password`, made for this rig. It is what `hermes webapp password` writes under
  `dashboard.basic_auth`, and the gateway listens on `LOCALHOST`: Hermes asks for a password on any
  host but the loopback names that it compares by case. A rig keeps its way of signing in until
  `rig-down`.
- A second `rig-up` of a running rig prints the same line and starts nothing.
- `rig-down` keeps the home for its logs (`logs/` for Hermes, `rig-logs/` for the processes and the
  model's requests). The next `rig-up` of that name deletes it and starts clean.
- `rig-smoke` **rewrites** `fixtures/<gateway version>/`. Record from a fresh rig.
- `rig-long` drives a running rig: 120 turns by default (some 500 rows), each with 4 KB of tool
  output, in `alpha`'s bot chat, or with a title in a new session. It takes about a minute. To time
  an opening of it, build the CLI with `--release` and run
  `ORTZI_LOG=1 ortzi --gateway <http_url> --token-file <file> open <id> [--wait ms] [--older] [--again]`.
  It prints a JSON line per push, and the core's timing lines on stderr.

### What a rig holds

| Bot | Chats and projects |
| --- | --- |
| `alpha` | A hidden `Bot Chat`; project `Atlas` with 2 sessions; project `Borealis` with 1; an empty project `Cassini`; 1 session without a project |
| `beta` | A hidden `Bot Chat` |

A `default` profile exists too: Hermes always has it. It has the display name `Harbor`.

`alpha` and `beta` carry the mark that the official apps give their bots, so that one bot chat can
message the other.

`alpha` has speech-to-text: a `command` provider that copies the audio to the transcript, so the
words of a voice note are its bytes and may carry a marker of the fake model. `beta` and `default`
have speech-to-text turned off. No model and no network are needed.

### What stands in for what a rig may not touch

- **`sudo`** is `tools/rig/bin/sudo`, first on the `PATH` of the gateway. It takes one line, says whether
  a password came and runs nothing. The processes of a rig also run with `no_new_privs`, so the real
  `sudo` could not work there. The fake model sends no command with `sudo` unless both hold.
- **The password manager** is `tools/rig/bin/bw`. Any master password unlocks it, and it holds nothing.
  An unlock leaves the empty file `rig-vault-unlocked` in the gateway's `HOME`.
- **The MCP tool server stand-in** is `tools/rig/bin/mcp-rig`, first on the `PATH` of the gateway.
  It checks each named environment variable before serving two made-up tools (`rig_ping`, `rig_echo`)
  over stdio JSON-RPC. Missing values or values starting with `wrong` or `bad` fail with `401 Unauthorized`
  so tests prove both the failed + Try again path and the connected path. It never prints a value.
- **A browser** is there only when `ORTZI_RIG_BROWSER` names a Chromium when the rig starts. The gateway
  runs it headless, for the pages `/login` and `/code` of the fake model. A login to save and a one-time
  code need it. `just core-rig-test` and `just desktop-rig-e2e` set it to the Chromium of the desktop
  tests, unless it is already set. When `CI` is set, `core-rig-test` leaves it as it is.
- `alpha` has the skills `rig-key-1` to `rig-key-8`. Each lacks its key `RIG_EXAMPLE_API_KEY_<n>`, which
  the gateway asks for once.

### Made-up providers with a quota

`rig-plans` gives a running rig the plugin `tools/rig/made_up_plans`, once. It calls no service: its
numbers come from `made-up-plans.json` in the rig's home, which a test may rewrite while the rig
runs, and each read is a line in `made-up-plans.log` there.

| Provider | Who has it | What it does |
| --- | --- | --- |
| Aster | `alpha` and `beta`, the same login | has a reading |
| Birch | `alpha`, the accounts "Work" and "Home" | has a reading for each |
| Cedar | `alpha` and `beta` | never answers |

`just core-rig-test` uses it on a rig of its own. That test takes about three minutes: it waits for
the two minutes that the core and the gateway leave between two reads.

## Sound on the emulator

The normal emulator starts with `-no-audio`, so its recorder hears nothing. For voice notes there
is a second one, on a Linux host with PipeWire or PulseAudio (`pactl`, `paplay`):

- `just android-emu-audio` starts it on port 5592 until Ctrl+C. It loads a null sink,
  `ortzi_test_mic`, plays a speech-like sound into it in a loop, and gives the sink's monitor to
  the emulator as its microphone. The host's default sink and source do not change. On Ctrl+C the
  emulator, the loop and the sink go away.
- `just android-audio-test` starts it, runs `OrtziRealMicTest` with the real recorder, and stops
  it. It clears the debug app's data on that emulator. The test says when the sound must be on or
  off, and the recipe mutes the monitor to match. It checks the bars, then records a file and
  decodes it.
  In every other run that test is skipped.

For silence by hand: `pactl set-source-mute ortzi_test_mic.monitor 1` (`0` for sound again).

Only one sound emulator (port 5592) can run at a time, because the host sound device is shared;
it starts with `-read-only` and can run alongside per-worktree emulators started with
`just android-emulator`. The AVD may hold a newer debug build than yours
(`INSTALL_FAILED_VERSION_DOWNGRADE`): install with `adb install -r -d`.

## The fake model

`tools/rig/fake_model.py` does what the prompt says. A marker in the prompt text is one model call;
markers run in order.

| Marker | The model call |
| --- | --- |
| `[[say TEXT]]` | Replies `TEXT`. |
| `[[echo]]` | Replies with the number of pictures and the words of the prompt as the model got them. |
| `[[print KB \| TEXT]]` | Says `TEXT`, then calls `terminal` with a command that prints about `KB` kilobytes (at most 40). |
| `[[stream N D]]` | Streams `N` chunks (`part1 `, `part2 `, …), `D` seconds apart. At most 400 chunks and 5 s. |
| `[[tool SECONDS \| TEXT]]` | Says `TEXT`, then calls `terminal` with `sleep SECONDS` (at most 60). A steer can arrive meanwhile. |
| `[[later SECONDS]]` | Calls `terminal` with a background `sleep SECONDS` that notifies. When it ends, the gateway writes its note into the conversation and the model answers it. |
| `[[background COMMAND]]` | Calls `terminal` with `COMMAND` in the background, line breaks kept. It may hold no `]`. |
| `[[run TAG \| TEXT]]` | Says `TEXT`, then runs `rm -rf ./ortzi-rig-scratch-TAG`, which makes Hermes ask for approval. The path does not exist. |
| `[[ask QUESTION \| A \| B]]` | Calls `clarify` with a question and choices. |
| `[[ask FIRST \| A \| B \|\| SECOND]]` | The same with several questions. A client gets them in one request when it sent the prompt with `clarify_batch`. |
| `[[pick QUESTION \| A \| B]]` | The same as `ask`, and he can pick more than one. |
| `[[key N]]` | Opens the skill `rig-key-N`, so the gateway asks for its key. |
| `[[connect NAME \| ENV …]]` | Calls `manage_connections` to install the stdio stand-in `mcp-rig` as `NAME` asking for each `ENV` (omit `\| ENV` for a no-key install). `[[connect enable\|disable\|remove\|rotate NAME]]` runs those MCP steps on `NAME`. |
| `[[sudo NAME]]` | Runs `sudo cat /etc/rig-NAME.conf` with the stand-in, so the gateway asks for the password. Without `NAME` it says which `sudo` the bot finds. |
| `[[vault unlock]]` | Asks for the master password of the stand-in. |
| `[[page login]] [[vault save_login]]` | Opens a page and asks for a login to save. |
| `[[page code]] [[vault enter_code]]` | Opens a page and asks for a one-time code. |
| `[[vault preview]]` | Asks for a login in the window of the desktop app of Hermes, which only that app has. |
| `[[preview URL \| LABEL]]` | Opens a page in the client with `desktop_preview` through `tool_call`, as Hermes defers it: a file path, a web or a `localhost` address. The label is optional. |
| `[[write PATH \| TEXT]]` | Writes a file. `AGENTS.md` is guarded, so Hermes asks for approval of the edit. |
| `[[delegate GOAL \| SECONDS \|\| GOAL \| fail]]` | Calls `delegate_task` with a task for each part. A subagent works for `SECONDS` (at most 60) and says `Checked. GOAL.`; with `fail` for the seconds, its model call is refused. A third part, `GOAL \| SECONDS \| WORDS`, is what that subagent says before its seconds. |
| `[[together read PATH \|\| search WORDS \|\| run COMMAND]]` | Makes several calls in one answer: `read_file`, `search_files` and `terminal`. The gateway runs reads and searches at once, and commands one after the other. One part alone is one call. |
| `[[fail STATUS \| MESSAGE \| SECONDS]]` | Refuses the model call with that HTTP status (400 without one) and that message. With `SECONDS` it sends them as `Retry-After`. `[[fail]]` alone is a 400. |
| `[[dm BOT \| TEXT]]` | Calls `message_agent` to send `TEXT` to the bot `BOT`. Only a bot chat has this tool. |

`| TEXT` is optional on `tool` and `run`. When the markers run out the reply is
`rig: done. last tool said: …`, or `rig: done.` if no tool ran. A request without tools gets `ok`.

Example: `Work. [[tool 4 | Running the tool first.]] [[stream 20 0.3]]`

Two markers are not model calls. They make a chat compress:

| Marker | What it changes |
| --- | --- |
| `[[big]]` | The first model call of this prompt says that its prompt took 128000 tokens. |
| `[[summary SECONDS]]` | A call without tools answers only after `SECONDS` (at most 60), as long as the marker is in what the call reads. The newest one counts. |

A `/compress` summarizes the chat, so a turn before it with `[[summary 20]]` makes it run 20 s. For an
automatic compaction, append
`compression: {threshold_tokens: 70000, protect_last_n: 2, prepare_ahead: false}` to the bot's
`config.yaml` and restart the rig; then eight turns with `[[print 12]]` and one with
`[[summary 15]] [[big]] [[tool 1]]` compact between the two model calls of that last turn. Without
`prepare_ahead: false`, 1.1.3 may summarize ahead and end the turn with no `compacting`.

## The smoke and the fixtures

`tools/rig/smoke.py` prints `PASS`, `FAIL` or `SKIP` and a reason for each scenario, and writes every
frame to `fixtures/<version>/<scenario>.jsonl`:

```json
{"viewer": "a", "dir": "send", "frame": {"jsonrpc": "2.0", "id": "a1", "method": "client.hello", "params": {}}}
{"viewer": "a", "dir": "rest", "path": "/api/profiles/projects/tree", "response": {}}
```

What a scenario typed as a key, a password or a code is recorded as `<value>`. Scenario `k` needs a rig
with a browser.

Local paths, the host name and the kernel release are replaced by `<rig-home>`, `<repo>`,
`<user-home>`, `<host>` and `<kernel>`.

## Findings

Where the real gateway differs from the research notes (kept outside this repository), or says something
the research does not. `file:n` is line `n` of a file in `fixtures/1.0.5/` unless another version is
named. Everything here was seen on 1.0.5 and again on 1.1.2 unless it says otherwise.

### The three questions

1. **What does the first viewer receive when the second viewer steers?** Only the ordinary events of
   the turn: `tool.complete`, `agent.step`, `message.delta`, `message.interim`, `session.info` and so
   on, to `message.complete`. No event names the steer or carries its text
   (`h-two-viewers.jsonl`: viewer `b` steers at :44, its reply is :54; no event on `a` has the text).
2. **When does the steer row appear in the stored transcript?** **After the turn.** The tool row is
   readable while the reply after it still streams, the steer row is not
   (`c-steer.jsonl`: every poll from :51 to :93 gives `user, assistant, tool`; `message.complete` is
   :98; the poll at :102 has `user, assistant, tool, user/steer, assistant`).
   **This changed.** On 1.1.3 the row of a `session.redirect` is in the transcript during the turn,
   and what follows it too: seen with probes for a redirect during a reply and during a command. On
   1.1.2 it was seen for a redirect during a reply (the rig case of a steer on several devices).
   `agent.step` follows the stored row. Not in a fixture.
3. **Do approvals arrive as events or JSON-RPC requests?** As **events**: `approval.request`, then
   `approval.settled` (`f-approval.jsonl:22`, `:27`). Questions too: `clarify.request`,
   `clarify.settled` (`g-question.jsonl:21`, `:24`). What needs a value of his, and a set of questions
   for a client that takes it whole, are JSON-RPC requests with an id `srq-…`: `secret`, `sudo`,
   `vault.unlock_prompt`, `vault.save_login`, `vault.code` and `clarify` (`k-requests.jsonl`). They are in
   `open_requests` of `session.resume` until answered, and `request.cancel` withdraws them.

### Differences from the research

| # | Research says | The gateway does | Evidence |
| --- | --- | --- | --- |
| 1 | Another device polls `session.transcript` after a tool batch to find the new steer row (W3, marked as inference; "untested" at the end). | On 1.0.5 it cannot: the row is not there until the turn ends. Newer versions store it during the turn (question 2). | `c-steer.jsonl:51-102` |
| 2 | Without `client.capabilities {server_requests:true}`, "approvals are withdrawn" (W5, (b)). | A client that sends neither `client.hello` nor `client.capabilities` still gets `approval.request`, can answer it, and the turn goes on. Sudo, secret and batch questions, the actual server requests, were not provoked. | `f-approval.jsonl:91`, `:95` |
| 3 | Messaging sessions are excluded by allowing the sources `desktop, gui, tui, cli, acp` (W1). | A session created with `source:"gui"` is stored as `source:"local"`, `created_source:"desktop"`. **That allowlist would hide every session Ortzi creates.** `session.active_list` says `gui` for the live ones and `local` for the idle bot chat. | `a-sign-in.jsonl:11`, `:14`; `i-working-state.jsonl:27` |
| 4 | `session.list {scope:"stored"}` gives `source, running, workspace, cwd, pinned` and drops hidden sessions (W1). | `scope:"stored"` returned **no rows** for these sessions. The default (live) scope returns them with `id, message_count, model, running, session_id, source, started_at, title` only, the hidden `Bot Chat` included. Closed and legacy sessions were not tried. REST `/api/profiles/sessions` does drop hidden ones and has `cwd` and `workspace`. | `a-sign-in.jsonl:11`, `:13`, `:14` |
| 5 | Stored rows have `row_id` (W3). | Tool rows in `session.transcript` have no `row_id` and no result: `name, context, args, tool_call_id`. The result is only in the live `tool.complete`. | `c-steer.jsonl:104` |

### Not in the research

- **Order rows by `row_id`, not `timestamp`.** The steer row (`row_id` 16) has a later timestamp
  than the assistant row after it (17). `c-steer.jsonl:104`.
- **Two row shapes.** `session.resume` returns `messages` with `content`; `session.transcript`
  returns `rows` with `text`. `j-reconnect.jsonl:38`, `c-steer.jsonl:104`.
- **Reconnect.** `client.hello` with watermarks and `session.events.since` replay what was missed,
  but no live event arrives until `session.resume`. The mid-turn snapshot holds only the user row and
  no `inflight`, so the text streamed so far comes only from the replay. `j-reconnect.jsonl:31`, `:38`.
  A replay that the ring has truncated was not tried.
- **A session without a `cwd` is not "without a project".** It takes `terminal.cwd` and shows in an
  automatic project named after that folder. Only a `cwd` that Hermes cannot group, here the rig's
  `HOME`, lands under "no project". Seen in the project tree after a smoke run; the committed
  fixtures come from a fresh rig and have no automatic project.
- **The gateway is not ready when the port opens.** It closes the socket with `4513 gateway_starting`
  for a while. A client should retry. Not recorded in a fixture.
- **Token sign-in echoes no subprotocol.** The client offers `hermes-gateway-v1`, the server selects
  none (scenario `a` prints `subprotocol=None`; the handshake is not a frame, so no fixture has it).
- **Ticket sign-in selects `hermes-gateway-v1`.** The client offers it with
  `hermes-gateway-ticket.<ticket>`. A ticket is good once; a second socket with it gets HTTP 403.
  Seen on 1.0.5 on a password rig.
- **The search of messages, `GET /api/sessions/search`.** Seen with probes, the same on 1.0.5 and
  1.1.2; not in a fixture.
  - It answers for one profile: without `profile` the default bot, and `profile=all` is a 404. 10 to
    30 ms a request on a small rig.
  - One row per chat: `role`, `session_id`, `lineage_root` and a `snippet` of about 40 tokens with
    `>>>` and `<<<` around each match and `...` where it is cut. There is no id and no time of the
    message.
  - It matches the start of a word, without case or accents. Quotes make a phrase. When no message
    holds all the words, chats with only some of them come back.
  - It also searches titles (a row with `role: null` and no marks), the output of tools
    (`role: "tool"`) and the arguments of their calls (`role: "assistant"` with JSON in the snippet).
  - Tool output can take the chat's only row although the words were said there too: seen when the
    message of his was long, and not when it was short.
- **Hermes puts `AGENTS.md` into the prompt** from the session's `cwd` up to the nearest folder that
  holds `.git`. A rig puts an empty `.git` in its home so that this repository's rules stay out.

### Confirmed

- No live marker for a steer, and `session.steer` answers `queued` (`c-steer.jsonl:26`).
- The steer is stored as `role:user, display_kind:"steer"` after the tool row, and
  `persisted_turn.user_row_ids` lists the prompt, then the steer (`c-steer.jsonl:98`, `:104`).
- `session.steer` waits for the end of the command that runs. `session.redirect` does not: the
  command goes on in the background (`status:"yielded_to_background"` in its result) and the bot
  reads the text at once. The row is the same `user/steer`. `l-redirect.jsonl`.
- `session.redirect` while the bot writes ends the reply there. The bot goes on in the same `segment`,
  its next text starting with an empty line, and `message.interim` and `message.complete` carry only
  the new part. The text is stored as a plain `user` row between two `assistant` rows.
  `l-redirect.jsonl`.
- A one-shot turn (`finite: true` on `prompt.submit`) sends no `message.interim`. `segment` stays 0,
  `offset` runs on over the turn, and a `message.delta` with `text: null` and no place ends each
  message that a tool follows. A redirect that ends a reply in such a turn does not store that reply.
  Seen with probes on 1.0.5, not in a fixture.
- Steers that the bot reads together are stored as one row, a line each. 1.1.2 names them all in
  `display_metadata.submission_ids`. Seen with a probe, not in a fixture.
- Stop with `hold_queue` ends the turn as `outcome:"cancelled"`, `status:"interrupted"`; the queued
  prompt waits for `prompt.resume_queue` (`e-held-queue.jsonl:33`, `:37`).

### Skills and commands

Seen on 1.0.5 and 1.1.2 with probes and in the live proof, not in a fixture.

- `commands.catalog {profile}`, or with `session_id`, gives the skills and the commands at once:
  `pairs` (name and text), `canon`, `commands`, `skills` (with `usage` and `origin`).
- `skills.changed` carries no session. A skill written into a profile while a client is connected
  was told of after 4 to 12 seconds.
- `prompt.submit` with `/skill words` loads the skill. As a steer during a turn it reaches the bot
  as bare text; queued, it loads the skill when its turn starts.
- A command that the gateway answers itself (`/context`, `/compress`) is `message.start` and one
  `message.complete`, with no `message.delta`, and the payload has no `usage` and no
  `persisted_turn`. A turn of the bot has them, `/plan` and `/learn` too. Neither the command nor
  its answer is stored.
- The row of `/plan`, `/learn` and `/init` is a long prompt of the gateway that opens with
  `[/plan — plan mode]`, `[/learn]` or `[/init]`, with what was typed inside it.
- A `/compress` that compresses writes the rows anew, under new ids. On 1.0.5 the rows that a new
  client then reads had messages of the head again, among those of the tail.

## 1.0.5 against 1.1.2

All twelve scenarios pass on both. Differences seen in the recorded traffic:

| What | 1.1.2 | Evidence in `fixtures/1.1.2/` |
| --- | --- | --- |
| **Replay merges deltas** | Consecutive `message.delta` events come back as one, with the last `seq`, the first `offset` and the joined text. 1.0.5 returns each. **A jump in `seq` in a replay is not a gap: place text by `offset`.** | `j-reconnect.jsonl:30` (1.0.5: `:31`) |
| Capability | New: `slash-exec-attachments-v1` | `a-sign-in.jsonl` |
| `gateway.ready` | New: `hud_origin`, `observe_computer`, `replay_paging` | any |
| `client.capabilities` reply | New: `device_bridge_allowlist`, `device_bridge_hardware` | `j-reconnect.jsonl` |
| Turn start | `turn_started_at` in `session.create`, `session.resume`, `session.info`, `session.active_list` rows | `i-working-state.jsonl` |
| `message.start` | New: `user_text`, `user_submission_id` | `b-plain-turn.jsonl` |
| `session.steer` reply | New: `submission_id` | `c-steer.jsonl:26` |
| `approval.request` | New: `boundary`, `created_at`, `deadline_at`, `runs_on`, `why` | `f-approval.jsonl:22` |
| `approval.request` of a guarded file | New: `file_diff` with the path and the change. 1.0.5 only says `<write to AGENTS.md>`. | `k-requests.jsonl` |
| `clarify.request` | New: `created_at`, `deadline_at` | `g-question.jsonl:20` |
| Others | `session.usage` adds `prompt_cache_miss`; `pending[]` in `session.resume` adds `detached_hold` | — |

No field or capability of 1.0.5 was missing from the 1.1.2 recordings.

The `message.start` `user_text` field may let another viewer show the prompt at once. That was not
tried.
