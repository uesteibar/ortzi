# Ortzi push relay

A small Cloudflare Worker that takes standard Web Push requests and forwards them to an Android phone through Firebase Cloud Messaging (FCM). Ortzi uses it so that the phone can hear about approvals, questions and bot replies while the app is closed.

## How the phone and the daemon use it

- The phone sends its FCM registration token to `POST /register` and gets back `{"endpoint":"<relay origin>/p/<sealed>"}`. The token is sealed inside that URL.
- The phone gives the endpoint, its P-256 public key and its auth secret to the Ortzi daemon, which runs next to your gateway.
- The daemon treats the URL as any Web Push endpoint. It encrypts each message for the phone (RFC 8291, `aes128gcm`), signs the request with VAPID (RFC 8292) and sends `POST /p/<sealed>`.
- The Worker unseals the token, checks the request and sends the encrypted body to FCM (HTTP v1) as `data.p`, base64url. `Urgency: high` becomes priority `HIGH`, `Topic` the collapse key and `TTL` the time to live. The app decrypts with its own keys.
- The phone and the daemon take the relay's origin from their configuration: `ORTZI_PUSH_RELAY_URL` when the app is built, and a setting of the daemon.

## Answers of `POST /p/<sealed>`

- `201`: sent.
- `400`: malformed VAPID, `TTL`, `Topic` or empty body.
- `404`: unknown or tampered endpoint. The daemon deletes the subscription.
- `410`: the device is gone (FCM `UNREGISTERED` or invalid token). The daemon deletes the subscription.
- `413`: body over 3000 bytes.
- `429`: rate limited. The daemon retries later.
- `502`: any other FCM failure. The daemon retries later. The body is `{"error":{"code":"upstream","message":...,"fcm":{"stage":"send"|"oauth"|"network","status":<HTTP status>,"code":"PERMISSION_DENIED","detail":"SENDER_ID_MISMATCH"}}}`. `status`, `code` and `detail` appear only when FCM or Google gave them; the token, the payload and FCM's message text never do.
- `500`: the relay is misconfigured, and the message names the setting.

`GET /` answers one line of plain text. Every other route answers `404`.

## Trust model

- The relay only sees ciphertext. It has no key to the message.
- It stores nothing: no KV, no D1, no logs of tokens, bodies or sealed ids. `wrangler.toml` turns Workers Logs off because they would record request paths.
- The sealed URL is the capability: whoever holds it can push to that one device, and only the sealing key can open it. The VAPID check is a sanity check on the request, not authentication.
- It can see which endpoint is called, when, and the body size. It sees the FCM token while forwarding it.
- Losing or changing `SEAL_KEY` invalidates every endpoint the relay handed out. Phones register again.

## Run your own relay

FCM tokens only work with the Firebase project the app was built for, so your own Android build needs your own relay.

- Create a Firebase project, add the Android app and use its `google-services.json` in the build.
- Create a service-account key for the project (Project settings, Service accounts, Generate new private key). It needs the Firebase Cloud Messaging API.
- Put `ORTZI_PUSH_RELAY_HOST=<hostname>` (a hostname you control on Cloudflare, such as `relay.example.com`) in `~/.config/ortzi/deploy.env`.
- Put `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` in `~/.config/ortzi/cloudflare-workers.env`, or set `ORTZI_CLOUDFLARE_ENV` to another file that has them.
- Put the Firebase key in `~/.config/ortzi/fcm-service-account.json`.
- Run `npm ci` in `relay/`, then `just relay-deploy` and `just relay-secrets`.
- `just relay-secrets` generates `SEAL_KEY` once into `~/.config/ortzi/relay-seal.key` (mode 600). Keep a backup of it.
- Build the app with `ORTZI_PUSH_RELAY_URL` set to `https://<hostname>`, and give the daemon the same origin.
- Without the scripts: `wrangler deploy` with your own custom domain and `--var RELAY_ORIGIN:https://<hostname>`, then `wrangler secret put SEAL_KEY` and `wrangler secret put FCM_SERVICE_ACCOUNT`.

## Configuration

- `RELAY_ORIGIN` (var): the relay's own origin, such as `https://relay.example.com`. It is the base of every endpoint and the `aud` a VAPID JWT must carry.
- `SEAL_KEY` (secret): 32 random bytes, base64 (`openssl rand -base64 32`).
- `FCM_SERVICE_ACCOUNT` (secret): the Firebase service-account JSON. The project id comes from it.
- `RATE_LIMITER` (binding, `wrangler.toml`): Cloudflare's rate limiter, 60 requests per 60 seconds per endpoint. Its limit lives in that file. Its `namespace_id` must differ from any other rate limiter of your account that should count apart.
- `RATE_LIMIT_PER_MINUTE` (var, optional): the limit of the fallback used when there is no `RATE_LIMITER` binding. Default 60. It is a fixed window in memory, per isolate, so it is best effort.
- `FCM_BASE_URL`, `OAUTH_TOKEN_URL` (vars, optional): replace the Google URLs. For local runs against a fake only.

## Develop

- `npm ci` in `relay/`, then `just relay-test` from the repository root: typecheck, the Worker's tests and the deploy-script tests.
- Tests inject the network, so they never call Google.
- `wrangler dev` reads secrets and vars from `relay/.dev.vars` (ignored by git). Use a free port, and `RELAY_ORIGIN=http://127.0.0.1:<port>` with the same port.
