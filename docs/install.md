# Install

Ortzi is two apps, one for the Mac and one for Android. Both connect to a Hermes Agent gateway that you run yourself.

## What you need

- **A Hermes Agent gateway.** Ortzi uses the gateway as it is: no plugin, and no change to Hermes. The official apps keep working next to it.
- **A Hermes release that was checked.** The tests run against Hermes 1.0.5 and 1.1.2. Before you upgrade Hermes, read [Upgrading Hermes](upgrade.md).
- **A way to reach the gateway from the device.** Ortzi talks to the gateway directly. There is no relay in between. Away from home, use your own VPN.
- **A sign-in:** the username and password of your gateway, or a session token.

## 🖥️ Mac

- **Needs:** a Mac with Apple silicon. There is no build for an Intel Mac.
- **Get it:** `Ortzi-<version>-arm64.dmg` from the [latest release](https://github.com/uesteibar/ortzi/releases/latest). Open it and drag Ortzi into Applications.
- **First start:** macOS may ask once to let Ortzi read its saved sign-in.
- **Updates:** the app looks for a new release at start, every six hours, and from "Check for updates…" in the app menu. It shows "Update available" in grey, with the notes, and you choose "Update and restart" or "Later".
- **Only updates signed with Ortzi's update key install.**

## 📱 Android

- **Needs:** Android 9 or later.
- **Get it:** the newest **Ortzi for Android** in the [releases](https://github.com/uesteibar/ortzi/releases), file `Ortzi-<version>.apk`. The release that GitHub marks as "Latest" is always the Mac's, so look for the name.
- **Install:** open the file. Android asks you to allow installs from the browser or the file app that opened it.
- **Updates:** the app looks for a new release at start, every six hours while it is open, and from "Check for updates" in Settings. It shows "Update available" in grey. The first time, Android asks you to allow installs from Ortzi.
- **Permissions:** the microphone, for voice notes, and the install of packages, for its own updates.
- **A build from source** is a debug build. It has another application id, installs beside a release, and does not update itself.

## Connect

- **Gateway address:** the address of your gateway, for example `http://host:9119`.
- **Sign in:** with the username and password, or choose "Use a session token instead".
- **Plain `http` is allowed.** Use it only on a network that you trust, such as your own VPN.
- **"Try the demo"** shows the app on made-up data, with no gateway.

## Not there yet

- **Push notifications** on the phone. A request shows in "Needs you" when the app is open.
- **An iPad app**, and a build for **Intel Macs**.
- **A Linux release.** The desktop app builds on Linux from source and is not tested as the Mac one is.

## From source

- **Tools:** [just](https://just.systems), Rust from [rustup](https://rustup.rs), Node.js for the desktop UI, and the Android SDK and NDK for the phone.
- **Desktop:** `just desktop-app-build` makes the app under `desktop/app/target/release/bundle`. It is not notarised and does not update itself.
- **Android:** `just android-build` makes `android/app/build/outputs/apk/debug/app-debug.apk`.
- **Checks:** `just verify`.

## When something fails

- **"Update available" does not show:** only an installed release looks for updates. A build from source does not.
- **The update does not install on the Mac:** download the `.dmg` of the newest release and put it over the app.
- **The update does not install on the phone:** allow installs from Ortzi in the system settings, then tap Install again.
- **The app cannot connect:** open the gateway address in a browser on the same device. If the browser cannot reach it, Ortzi cannot.
