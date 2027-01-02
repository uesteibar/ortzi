# Push on the phone

Decisions made while building Push 3 (the shared core push layer and Android FCM notifications).

## 1. One RFC 8291 copy in `ortzi-core`

`daemon/src/webpush.rs` already implemented RFC 8291 (`aes128gcm`) encryption and decryption. The
encryption, decryption, key validation and key generation moved to `core/src/webpush.rs`, exported
to Kotlin via UniFFI (`generate_push_keys`, `decrypt_push_bytes`, `decode_push_payload`), and
`daemon/src/webpush.rs` re-exports them while keeping RFC 8292 VAPID signing and topic hashing in
the daemon.

Payload parsing and strict validation (`v == 1`, known `type` and `kind`) also live in
`core/src/webpush.rs`, so an unknown version, type or kind returns `None` before the Android shell
touches `NotificationManager`.

## 2. Core daemon client, presence and Notifications view model (shared with Mac)

`core/src/push.rs` holds:

- **`DaemonClient`**, authenticating with the same gateway `Address` / `Credential` (`Token` or
  `Password(Arc<SignIn>)`) that `GatewayBackend` already owns, including automatic retry after a
  401 on password logins. Shells never handle raw gateway access tokens for push.
- **`Presence`**, a pure state machine on the core's `Clock`: `active` holds when `in_front` is
  true and `now - last_input < 3 min`; a beat goes out immediately on every change of `active` or
  `open`, every 30 s while `active`, and with `active: false, open: null` as soon as the app leaves
  the front. The `others_active` boolean from `PUT /v1/presence/<id>` is kept in the core for the
  Mac slice (`others_active()`).
- **`PushSettingsState`**, joining the roster's bots (display order, name, face) with
  `GET /v1/settings`. `set_bot_push_setting` patches one switch and, on failure, keeps the previous
  boolean and records the daemon's error message on that bot's row. The fixture core serves made-up
  settings matching the approved demo so the demo app and screen tests work offline.

All push methods are exported on `OrtziCore` via UniFFI and on `bridge::Call` (with TypeScript
bindings) so Push 4 on macOS can reuse them directly.

## 3. Firebase config without checking secrets into git

Instead of applying the `com.google.gms.google-services` Gradle plugin (which requires a checked-in
or pre-copied `google-services.json` and can break across AGP major versions), a small variant task
(`GenerateGoogleServicesRes` in `android/app/build.gradle.kts`) looks for `android/app/google-services.json`
(gitignored; written by CI from `GOOGLE_SERVICES_JSON`), then `ORTZI_GOOGLE_SERVICES_JSON`, then
`~/.config/ortzi/google-services.json`. When found, it writes the standard Firebase string
resources (`google_app_id`, `google_api_key`, `project_id`, `gcm_defaultSenderId`,
`google_storage_bucket`) into the variant's generated `res` directory and sets
`BuildConfig.PUSH_FIREBASE_CONFIGURED = true`. Without the file (or with `-PortziWithoutPush`), it
writes an empty `<resources />`, sets `PUSH_FIREBASE_CONFIGURED = false`, and the APK still builds
and runs cleanly with Notifications explaining that push is not configured in this build.

`ORTZI_PUSH_RELAY_URL` is read from Gradle properties or the environment into
`BuildConfig.PUSH_RELAY_URL` (empty when unset). No relay origin or Firebase value is ever tracked
in git.

## 4. Private keys and backup exclusions

`KeystorePushKeyStore` generates the device UUID, P-256 key pair and 16-byte auth secret once via
`ortzi-core` and stores them AES-256-GCM encrypted under an Android Keystore key in
`ortzi_push_secret` SharedPreferences, which is excluded from both `backup_rules.xml` and
`data_extraction_rules.xml`. `PushIdentity.toString()` redacts `privateKey` and `auth`, and neither
value is logged.

## 5. Permission card (design gap filled)

Contract point 15 asks for a short post-sign-in card ("Get a push when a bot needs you") before
Android's `POST_NOTIFICATIONS` prompt on API 33+. It sits at the top of Home using the existing
"Needs you" tray surface (`OrtziColors.Tray`, `OrtziRadii.Tray` = 20 dp), 16 sp SemiBold title,
13.5 sp `Ink2` body line, `PrimaryButton("Turn on")` and `QuietButton("Not now")`, with no extra
colour or shadow.

## 6. Notifications sheet and `android-rig-test`

`NotificationsSheet.kt` follows the owner-approved `checks.html` layout ("Checkboxes in two
columns" with the Push address field at the end of the sheet), using the app's existing `CheckBox`
(18 dp, `R1`), 72 × 52 dp checkbox touch cells, 28 dp `BotFace`, and single-line ellipsised names
so long bot names never crowd the switches.

To stay within the 36-test limit in `emulator-tests.txt`, the live rig push checks (real
`ortzi-daemon` + `ortzi-fake-relay` on a Hermes v1.1.3 password rig: device registration, active
presence reaching the daemon, settings toggle reaching `GET /v1/settings`, and disconnect deleting
the device) run inside `OrtziRigTest.connectWithPassword_refusedThenSignsInRestartsAndDisconnects`
when `just android-rig-test` supplies the daemon and fake-relay instrumentation arguments.
