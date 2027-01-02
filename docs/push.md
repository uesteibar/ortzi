# Push: the wire contract

How the gateway, the push daemon, the relay, the phone and the Mac talk about notifications. It is
fixed: every part is built against it, and a change to it is made here first, for all of them. The
setup of the daemon follows the contract ("Setting up the daemon").

```
gateway ── hooks.outbound ──▶ daemon ── Web Push (encrypted) ──▶ relay ── FCM ──▶ Ortzi on the phone
```

## 1. Standards

- Encryption: RFC 8291 with `Content-Encoding: aes128gcm` (RFC 8188). The phone makes a P-256 key
  pair and a 16-byte auth secret. The daemon encrypts each message to `p256dh` + `auth`.
- Sender authentication: RFC 8292 VAPID. The daemon makes one P-256 key pair on first start and keeps
  it in its home (`vapid.key`, mode 600). The JWT `aud` is the origin of the endpoint, `exp` at most
  12 h ahead, `sub` left out unless configured.
- Headers from the daemon: `User-Agent: ortzi-daemon/<version>` on every call to the relay (the live
  relay sits behind Cloudflare, which refuses some default user agents: Python's urllib gets 403, an
  empty one passes); `TTL: 86400`; `Urgency: high` for `show`, `normal` for `clear`;
  `Topic: <topic>`; `Authorization: vapid t=<jwt>, k=<base64url public key>`.
- `<topic>` is the first 22 characters of base64url(SHA-256(conversation id)): a session id is
  longer than the 32 characters RFC 8030 allows. The relay makes it the FCM collapse key.
- An endpoint that answers 404 or 410: the daemon deletes that subscription. 429 or 5xx: it retries
  with backoff, at most 3 tries, and never blocks the hook receiver.
- The daemon sends only to endpoints under the relay origin in its configuration. Any other endpoint
  is refused at registration.

## 2. Daemon HTTP API (the apps call it)

Base URL: the daemon address from the app's Settings. JSON bodies. Errors:
`{"error":{"code","message"}}`, and the message says how to fix it.

- Every call carries `Authorization: Bearer <the app's gateway session token>`. The daemon checks the
  token with one authenticated gateway call and keeps a good answer for 5 minutes. A bad token: 401.
- `GET /v1/status` → `{"ok":true,"version":"<daemon version>","devices":<n>}`. Settings uses it to say
  that push works.
- `PUT /v1/devices/<device id>` with `{"endpoint":"https://…","p256dh":"<base64url>","auth":"<base64url>","name":"<phone model>"}`
  → `200 {"device":{"id","created_at"}}`. Upsert. The device id is a UUID that the phone makes once
  and keeps.
- `DELETE /v1/devices/<device id>` → `204`. Signing out of Ortzi on the phone calls it.
- `PUT /v1/presence/<device id>` with `{"app":"phone"|"mac","active":true|false,"open":"<conversation id>"|null}`
  → `200 {"others_active":true|false}`.
  - **Active** (the core decides, the same rule for both apps): the Ortzi window is in front (Mac:
    focused and not hidden; phone: in the foreground, screen on) and the owner gave it input in the last
    **3 minutes** (the owner, 2027-01-01).
  - Sent at once on every change of `active` or `open`, and every 30 s while the app runs in front.
    The phone sends `active:false` when it goes to the background. A device with no beat for 60 s
    counts as away.
  - `open` is the conversation on screen, or null.
  - `others_active` says whether another device is active now. The Mac uses it for its own
    notifications (section 6).

- `GET /v1/settings` → `{"bots":{"<bot profile>":{"bot_chat":true,"sessions":true}}}`. Every bot
  of the gateway is listed; a bot he never changed has both `true`.
- `PATCH /v1/settings/bots/<bot profile>` with `{"bot_chat":false}`, `{"sessions":true}` or both →
  `200` with that bot's whole object. An unknown profile: 404.
  - **Per bot, the same on every device (the owner, 2027-01-01):** `bot_chat` covers everything from the
    bot's chat (replies, approvals, questions and other prompts); `sessions` covers the prompts in
    the bot's other sessions. Default both on.
  - A change acts from then on: a notification already up stays until its next change. An item
    held while he was active is dropped when its switch goes off before it rings.

The daemon stores the devices, the settings and its VAPID key in its home. Open prompts, held items
and presence live in memory: a restart forgets them.

## 3. Relay

A stateless forwarder from Web Push to FCM:

- `POST /register` with `{"token":"<FCM registration token>"}` → `200 {"endpoint":"<relay origin>/p/<sealed>"}`.
  The token is sealed with the Worker secret `SEAL_KEY`. The relay stores nothing.
- `POST /p/<sealed>` is a standard Web Push request (section 1). The relay checks the VAPID JWT (well
  formed, signed by `k`, `aud` = relay origin, `exp` in the future), a body of at most 3000 bytes and
  a rate limit per endpoint, then sends to FCM HTTP v1 with the body in `data.p` (base64url),
  `android.priority` HIGH for `Urgency: high`, `collapse_key` = Topic, `ttl` = TTL.
- Answers: `201` sent, `400` bad VAPID, `404` unknown endpoint, `413` too big, `429` rate limited,
  `410` device gone, `502` other FCM failure (with `error.fcm`).
- The relay origin is configuration: the Worker's env, the phone's build-time `ORTZI_PUSH_RELAY_URL`,
  the daemon's configuration. The hostname is in no tracked file.

## 4. Payload

Plaintext JSON before encryption, at most 2800 bytes (the daemon shortens `text` to fit).

- Show:
  `{"v":1,"type":"show","conversation":"<session id>","profile":"<bot profile>","bot":"<bot display name>","title":"<conversation title>","bot_chat":true|false,"kind":"approval"|"question"|"sudo"|"secret"|"vault"|"reply","text":"<one line, at most 140 characters>","count":<n>,"alert":true|false,"at":<ms>}`
  - `kind` and `text` describe the newest open item of the conversation. An approval: its description
    and command (`recursive delete: rm -rf ./x`). A question: the question. Sudo, secret, vault: what
    the gateway asks for, never a value. A reply: the start of the reply.
  - `count`: the open prompts of the conversation, plus 1 for an unread reply in a bot chat.
  - `alert` is false when the daemon sent a `show` for this conversation less than 2 minutes ago, so
    a burst alerts once. A change of `count` in either direction sends a silent `show`.
- Clear: `{"v":1,"type":"clear","conversation":"<session id>"}`, when `count` drops to 0.
- The phone shows one notification per conversation, tagged with its id. A `show` replaces it, a
  `clear` removes it. All of them sit under one Ortzi summary. Channels: `kind` reply → "Bot replies";
  every other kind → "Needs you".
- A tap opens the conversation: with the card docked for a prompt, the bot chat for a reply.
- Clients ignore an unknown `v`, `type` or `kind` and show nothing for it.

## 5. Rules (daemon)

- Hooks come from `hooks.outbound`, one entry in each bot profile's `config.yaml` (an entry in the
  top-level one alone sends nothing for the bots' sessions: proven on a rig at 1.1.3). The daemon
  listens for them on 127.0.0.1 and checks `X-Hermes-Signature-256` (HMAC-SHA256 over the raw body)
  with its secret. A bad or missing signature: 401, and nothing happens.
- `on_session_prompt` opens an item: `session_id`, `extra.kind`, `extra.prompt_id`, `extra.params`
  (what is asked), `extra.params.deadline_at`. Kinds: `approval`, `clarify` → `question`, `sudo`,
  `secret`, `vault.*` → `vault`.
- `on_session_prompt_settled` (same `prompt_id`) closes it.
- `on_session_end` with `extra.completed` true and `failed`, `interrupted` false, in a bot chat, opens
  a reply item. A bot chat is a profile's `canonical_session` in `profiles.list`. The daemon reads
  the reply's text and the names from the gateway, with its own sign-in. A reply in a session, a
  failed turn and a stopped turn open nothing.
- **Settings (section 2):** an item in a bot chat opens only when that bot's `bot_chat` is on; a
  prompt in another session only when its `sessions` is on. The hook's `profile` names the bot.
- A prompt past its `deadline_at` closes.
- A reply item closes when any device reports `open` = that conversation.
- **Quiet while he is there:** while any device is active, nothing is sent for a new item; it is
  held. When no device is active any more, every conversation that still has an open item gets one
  `show` (alerting). Closing an item sends the silent `show` or the `clear` at once, active or not.
- One `show` per conversation and change. No more than one alerting `show` per conversation in 2
  minutes.

## 6. The Mac (the owner, 2027-01-01: "A macOS notification too")

No push reaches the Mac. While Ortzi runs and its window is not active, the Mac shows a macOS
notification for the same items and the same rules, from what its own gateway connection sees:
a new request in any conversation, a finished reply in a bot chat, filtered by the per-bot
settings it reads from `GET /v1/settings`. It stays quiet while `others_active` is true, and while
the Mac itself is active. One notification per conversation,
replaced or removed as on the phone. A click opens the conversation. Ortzi closed: nothing
(`plan.md`).

## 7. Configuration, never in code

- Daemon: gateway URL, its sign-in (made once: `ortzi-daemon sign-in`, masked password, kept in its
  home with mode 600), the hook listener (`127.0.0.1:<port>`), the hook secret, the app listener
  (the tailnet address), the relay origin, its home.
- Phone: the relay origin at build time (`ORTZI_PUSH_RELAY_URL`), Firebase from
  `google-services.json` at build time (gitignored; a CI secret for releases), the daemon address in
  Settings.
- Mac: the daemon address in Settings.

## 8. How this daemon reads the contract

Where the contract leaves a choice, `ortzi-daemon` makes these (`docs/decisions/push-daemon.md`):

- `created_at` of a device is epoch milliseconds, like `at`.
- The 2 minutes of `alert` run from the last **alerting** `show` of the conversation. A silent `show`
  does not start them again, or an item held while he was active could ring never.
- An item that closes before it rang (held, and no notification up for its conversation) sends
  nothing: the phone has nothing to change.
- A held item is "on the phone" once any `show` of its conversation went out, silent or not; a
  switch that goes off drops only items that no `show` carried yet.
- The hooks are taken at `POST /hook` on the hook listener. A body that is signed but says nothing
  for push (another event, an unknown prompt kind) gets `204` too.
- The `title` of a session is its stored title or preview, as the apps list it, else `Untitled`.
  A bot chat's is `Bot chat`. `text` for sudo, a key and the password manager is made from what
  the gateway names: `Password for sudo: <command>`, the key's prompt or `The key <NAME>`,
  `Unlock <vault>`, `A code for <site>`, `Save the login for <site>`.
- A reply that is only the gateway's marker for nothing to say (`[SILENT]` and the like) opens
  nothing.

### How the phone reads the contract

- Every call from the app to the relay (`/register`) and the daemon carries `User-Agent:
  ortzi/<version>`.
- When the app leaves the front (backgrounded or screen off), the core reports `active: false` and
  `open: null` immediately; while active it beats every 30 s, and at 3 minutes without input it
  reports `active: false` with the current `open` and stops beating until input or a state change.
- One notification per conversation is tagged with its conversation id under one Ortzi group
  summary (`ortzi_needs_you` "Needs you" for `approval`/`question`/`sudo`/`secret`/`vault`;
  `ortzi_bot_replies` "Bot replies" for `reply`). `alert: false` updates silently without sound or
  vibration; `clear` removes the conversation's notification and removes the summary once no
  conversation notifications remain.
- Turning "On this phone" off in Notifications, or tapping "Disconnect" in Settings, calls
  `DELETE /v1/devices/<device id>`.

### How the Mac reads the contract

- The Mac shares the daemon's notification rule engine (`core/src/push_rules.rs`) inside
  `ortzi-core` (`core/src/notices.rs`), so holding while active, 2-minute alert rate limiting,
  per-bot switches and one-line truncation behave identically to the phone.
- Because `PUT /v1/presence/<device id>` returns only `{"others_active": true|false}` and not
  which conversation another device has open, the Mac closes a bot chat's reply notice when the
  gateway's read mark clears `unread`, and closes any conversation's notice when that conversation
  is opened on the Mac.
- While a push daemon address is configured on the Mac, the core refreshes `PUT /v1/presence/<id>`
  every 30 s even while inactive (sending `active: false, open: null`) so `others_active` stays
  current when another device comes online or goes away without keeping the phone quiet.
- Even without a daemon address configured, the Mac evaluates notifications locally with default
  switches (`bot_chat: true`, `sessions: true`) and enforces the 3-minute idle window on its own
  clock.
- "On this Mac" in Settings is a local preference and does not change the daemon. The Mac never
  registers a Web Push device (`PUT /v1/devices/<id>`).

## Setting up the daemon

The daemon runs next to the gateway, as the user the gateway runs as or another one. It needs
Hermes 1.1.3 or newer (the prompt hooks) and a gateway with a password sign-in.

1. Build it: `cargo build --release -p ortzi-daemon`, and copy `target/release/ortzi-daemon` to
   `~/.local/bin/`.
2. Write its home, `~/.config/ortzi-daemon/config.toml`, mode 600 (it holds the hook secret; the
   daemon refuses a file that others can read):

   ```toml
   gateway = "http://127.0.0.1:<gateway port>"
   hook_listen = "127.0.0.1:<hook port>"      # loopback only
   hook_secret = "<a long random string>"     # e.g. `openssl rand -hex 32`
   app_listen = "<tailnet address>:<app port>"
   relay = "https://<relay host>"
   # vapid_subject = "mailto:<address>"       # optional
   ```

3. Sign it in once: `ortzi-daemon sign-in --username <user>` asks for the password, masked
   (`--password-file <file>` reads it from a file). It keeps the username and the password in
   `sign-in.json`, mode 600, and signs in with them again whenever the gateway ends its bearer.
4. Give **each bot profile** a hook entry, in `<Hermes home>/profiles/<bot>/config.yaml` (an entry
   in the top-level `config.yaml` alone sends nothing for the bots' sessions), and restart the
   gateway:

   ```yaml
   hooks:
     outbound:
     - name: ortzi-push
       url: http://127.0.0.1:<hook port>/hook
       events: [on_session_prompt, on_session_prompt_settled, on_session_end]
       secret: <the hook_secret of config.toml>   # or secret_env: <a variable that holds it>
       timeout: 5
   ```

5. Run it as a user service: copy `daemon/systemd/ortzi-daemon.service` to
   `~/.config/systemd/user/`, then `systemctl --user daemon-reload` and
   `systemctl --user enable --now ortzi-daemon`. `journalctl --user -u ortzi-daemon` shows its log:
   which device got a push and how the relay answered, never a text or a token.
6. In Ortzi's Settings on the phone and the Mac, give the daemon address (`http://<tailnet
   address>:<app port>`). `GET /v1/status` then says that push works.

The daemon keeps in its home `config.toml`, `sign-in.json`, `vapid.key`, `devices.json` and
`settings.json`. A restart forgets open prompts, held items and presence.

### The fake relay

`ortzi-fake-relay [address]` answers as the relay does and keeps what it gets, decrypted with the
public test key pair of RFC 8291, Appendix A. It prints its origin and the keys to register a
device with. `POST /register`, `POST /p/<sealed>`, `GET /keys`, `GET /pushes` (every push with its
headers and payload) and `POST /fail {"status","times"}` (the next pushes get that status).
`just daemon-rig-test` runs the daemon between a rig and this relay.
