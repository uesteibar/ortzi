# The push daemon

Decisions of the daemon's pull request (`docs/push.md` is the contract, section 8 its readings).

- **A crate of its own on the core.** `daemon/` is a workspace binary, `ortzi-daemon`. The core
  gained one public piece for it, `ortzi_core::Reader` and `token_works`
  (`core/src/gateway/reader.rs`): the core's own password sign-in, REST and WebSocket, and its
  names for bots, titles and bot chats, so the phone and the push name a conversation alike.
- **It keeps the password, not the bearer.** The gateway's bearer ends, and the core's sign-in
  signs in again with the password when a call is refused. `sign-in.json` (mode 600) holds the
  username and the password; `config.toml` holds the hook secret and must be mode 600 too. A
  refresh token would need a flow the core does not have.
- **The rules are a pure state machine** (`daemon/src/rules.rs`) on the core's `Clock`. A hook
  is answered at once and queued; hooks are taken one after another (a settled hook never passes
  its prompt), messages go out one after another (a `clear` never passes its `show`), and to all
  devices at once.
- **2 minutes from the last alerting `show`.** Section 4 says "a `show` less than 2 minutes ago",
  section 5 "no more than one alerting `show` in 2 minutes". Counting every `show` would let a
  silent one (an item closed while he was active) keep a held item from ringing when he leaves.
  Counting alerting ones meets section 5 and the "burst alerts once" of section 4.
- **A held item that closes sends nothing**, and a switch that goes off drops only the items no
  `show` carried yet: the phone has nothing to change, and a silent `show` would put up a
  notification while he is there.
- **Going away rings every open conversation once**, within its 2 minutes, as section 5 says:
  also one that rang before he came back. It is a reminder, and the limit keeps it to one.
- **The bots are read on each hook** that needs them (one `profiles.list` on loopback), with the
  last good answer kept for when the gateway cannot be read. No cache to go stale when a bot chat
  is made.
- **A read that fails still rings a prompt**: the bot's profile name stands for its name and title.
  A reply whose text cannot be read opens nothing.
- **hyper, not a framework,** for three small listeners (hooks, apps, the fake relay); `p256` for
  the curve, because `ring` takes no private key from bytes (the RFC 8291 vector and a receiver
  need that). `ring` does the rest: HMAC, HKDF steps, AES-128-GCM.
- **The fake relay's keys are RFC 8291's test pair**: public, fixed, so a test of the phone can
  register with them and read what the daemon sent.
- **User-Agent `ortzi-daemon/<version>` on every relay call** (PM, 2027-01-01): the live relay is
  behind Cloudflare, which refuses some default agents.
