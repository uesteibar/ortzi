# Releases

A tag makes a release. GitHub Actions builds, signs and publishes it: `release-mac.yml` and `release-android.yml`. Nothing is published unless every step passes.

## Cut a release

- Add the version at the top of `changelog.json` (its date, and at most eight changes of one line each), and merge that into `main`. A tag without it fails.
- A release runs the phone tests on the shrunk build: before a phone tag, `just android-shrunk-test` and `just android-rig-test "" shrunk` pass on `main`.
- Mac: `git switch main && git pull && git tag desktop-v1.2.3 && git push origin desktop-v1.2.3`
- Phone: `git switch main && git pull && git tag android-v1.2.3 && git push origin android-v1.2.3`
- One version number can serve both apps. Never use a number again.
- "Latest" on GitHub must always be a Mac release: the Mac app reads its update there. Do not mark another release as Latest.

## Secrets

Add each in the repository: **Settings → Secrets and variables → Actions → New repository secret**, or with `gh secret set NAME`, which asks for the value. A file goes in as base64: `base64 < file | gh secret set NAME`.

- `APPLE_CERTIFICATE`: your "Developer ID Application" certificate with its private key, exported from Keychain Access as a `.p12`, in base64.
- `APPLE_CERTIFICATE_PASSWORD`: the password of that export.
- `APPLE_API_KEY`: the key ID of an App Store Connect API key (Users and Access → Integrations), used to notarise.
- `APPLE_API_ISSUER`: the issuer ID on the same page.
- `APPLE_API_KEY_B64`: the `.p8` file of that key, in base64. Apple lets you download it once.
- `TAURI_SIGNING_PRIVATE_KEY`: the private half of the update key, the whole file: `gh secret set TAURI_SIGNING_PRIVATE_KEY < file`.
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password.
- `ANDROID_KEYSTORE_B64`: the phone's keystore, in base64.
- `ANDROID_KEYSTORE_PASSWORD`: the password of the keystore.
- `ANDROID_KEY_ALIAS`: the name of the key in it (`ortzi` below).
- `ANDROID_KEY_PASSWORD`: the password of the key. With the command below it is the keystore's.

## The update key (once)

- `cd desktop/ui && npm ci && npx tauri signer generate -w ~/keys/ortzi-update.key`, with a password. Keep the files outside the repository.
- The private half, `ortzi-update.key`, goes into the secret `TAURI_SIGNING_PRIVATE_KEY`.
- The public half, the text in `ortzi-update.key.pub`, replaces `REPLACE_WITH_THE_UPDATE_PUBLIC_KEY` in `desktop/app/tauri.release.conf.json`. Commit it. The Mac release fails while the placeholder is there.
- Keep a copy of both halves and the password somewhere safe. Without them the installed app can never take another update.

## The phone keystore (once)

- `keytool -genkeypair -keystore ~/keys/ortzi-release.jks -alias ortzi -keyalg RSA -keysize 4096 -validity 10000`
- Keep a copy of the file and its password somewhere safe. A release signed with another key does not install over the app.

## The first signed install

- Phone: the release has another application id than the debug build (no `.debug`), so it installs beside it. Uninstall the debug app once, then sign in again in the new one.
- Mac: download the `.dmg` of the release and drag Ortzi into Applications, over the hand-made app. macOS may ask once to let it read the saved sign-in. From then on it updates itself.

## When a release job fails

- Open the run in the **Actions** tab and read the step that failed. No release is published.
- "Missing secret" or "public half of the update key": add it, then **Re-run all jobs**. A change in the repository needs a new tag.
- Apple rejects the app: `xcrun notarytool log <submission id> --key <file.p8> --key-id <key ID> --issuer <issuer ID>` says why.
- To move a tag after a fix, and only if it has no release: `git push origin :refs/tags/desktop-v1.2.3 && git tag -d desktop-v1.2.3`, then tag again.
- If "Publish the release" failed halfway, delete the draft release before you run it again.
- A published release with a fault: do not replace its files. Release the next version.
