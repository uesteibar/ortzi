# Push on the Mac

Decisions made while building Push 4 (core Mac notification rules, Tauri notification plugin,
presence reporting, and the Mac Settings Notifications section).

## 1. One shared rule engine in `ortzi-core`

`daemon/src/rules.rs` already implemented the exact notification rules of `docs/push.md`, section
5 (one notice per conversation, 2-minute alerting gap, holding while active, releasing on going
away, per-bot `bot_chat` / `sessions` filtering, dropping held items when a switch turns off, and
140-character one-line truncation). Rather than duplicating those rules, `daemon/src/rules.rs`
moved to `core/src/push_rules.rs` and `daemon/src/rules.rs` re-exports it.

`Rules` gained three small helpers for the Mac:

- `set_quiet(bool)` for `mac_active || others_active`, reusing `Rules::settle` to release held
  notices when neither is true any more.
- `close_conversation(id)` when a conversation is opened on the Mac.
- `close_reply(id)` when another device reads a bot chat (detected via the gateway's read mark
  clearing `conv.unread`, since `PUT /v1/presence` returns only `others_active`).

## 2. Observing gateway state in `core/src/notices.rs`

`MacNotices` runs inside `OrtziCore::run` whenever `configurePush` has been called with
`app: "mac"`. It snapshots the initial online roster as baseline so startup never replays old
requests or replies, then tracks:

- Request open/settle transitions on `conv.request` (ignoring `Request::Connection` and
  `Request::Unsupported`, matching the daemon's `Kind::of_prompt`; whether connection prompts
  should ring on phone and Mac is a later decision).
- Newly finished non-silent replies in loaded bot chats (`ConversationKind::BotChat`), suppressing
  failed turns (followed by `ItemBody::Failed`), stopped turns (`OrtziCore::stop`), and live-to-
  stored row retirements so a single reply never double-notifies.
- Read-elsewhere transitions (`conv.unread: true -> false`) and Mac viewing transitions
  (`in_front && open == Some(id)`).

Notifications are pushed as `Push::Notice(Notice)` (`Notice::Show` with `alert`, `replace`,
`title`, `subtitle`, `text`, `count`, `at_ms`; or `Notice::Remove`) so the desktop shell only
mirrors core decisions.

## 3. Keeping `others_active` fresh while inactive on the Mac

When a daemon URL is configured for `PushApp::Mac`, `PushController`'s background worker polls
`PUT /v1/presence/<id>` every 30 s even when the Mac is inactive (`active: false, open: null`).
Sending `active: false` never suppresses phone push, while letting the Mac learn within 30 s when
the phone becomes active or goes away (and immediately triggering `OrtziCore::tick` when
`others_active` changes so held notices appear without waiting for UI activity).

Without a daemon URL, the Mac still schedules the 3-minute idle wakeup so notices held while the
Mac was active release as soon as the user goes idle.

## 4. `tauri-plugin-notification` in `desktop/app`

`desktop/app/Cargo.toml` pins `tauri-plugin-notification = "=2.8.1"` (the latest 2.x release,
matching the pinned style of `tauri-plugin-updater` and `tauri-plugin-window-state`). A thin Rust
module (`desktop/app/src/notifications.rs`) wraps the plugin behind a testable `Backend` trait:

- Maintains a stable numeric `i32` id per conversation so updates replace in place and removals
  target the same id.
- Exposes `notification_permission`, `notification_request_permission`, `notification_show`,
  `notification_remove`, and `notification_open_settings` (`x-apple.systempreferences:...` on
  macOS) without widening the webview's capability surface.
- Registers `on_action` on setup to unminimize/show/focus the main window and emit
  `open-notification` with the conversation id on click.

**Platform note on `tauri-plugin-notification = "=2.8.1"` on macOS:** in its 2.8.1 desktop
implementation (`notify-rust` / `mac-notification-sys`), `permission_state()` and
`request_permission()` return `Granted` unconditionally, `show()` does not replace an existing
banner in place, and `remove_active()` is a no-op on macOS (while working on Linux via D-Bus
`CloseNotification`). Today on macOS with this plugin:

- Answered notifications stay in Notification Center until he clears them.
- `Backend::replaces_in_place()` returns `false` on macOS (`true` elsewhere), and `Notifications`
  tracks which conversations currently have a banner up (cleared by `notification_remove`). On
  macOS, a silent update (`alert: false`) for a conversation whose banner is already up posts
  nothing so only one banner appears per conversation until it is answered; once removed, a new
  request always posts even within 2 minutes of the earlier one.
- The refused permission state cannot show on macOS because the plugin always reports `Granted`.

Native macOS notifications (`UNUserNotificationCenter`) follow as separate work.

## 5. Settings UI and presence reporting in `desktop/ui`

- `usePush` runs inside `App.tsx` only when `LeavingContext` is present (Demo or Gateway in the
  desktop app, never in a plain browser or on the Connect screen). It persists one UUID device id
  in `prefs`, calls `configurePush(..., "mac")`, reports `reportFront` on `focus`/`blur`/
  `visibilitychange`, throttles `reportInput` (`pointerdown`/`keydown`) to at most once per second,
  and reports `reportOpen` on conversation changes — all fire-and-forget so nothing blocks the UI.
- `NotificationsSection` follows the owner-approved `checks.html` Mac tab ("Checkboxes in two
  columns") with measurements verified in Chromium (480 px dialog, 68 × 40 px checkbox cells,
  22 px avatars, 236 × 32 px Push address input, single-line ellipsised long bot names with zero
  horizontal overflow). Turning "On this Mac" off is stored locally in `prefs` and never mutates
  the daemon.
