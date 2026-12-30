# Ortzi

*An opinionated Hermes client: your bots, your sessions, and nothing else.*

Ortzi is a client app for a self-hosted Hermes Agent gateway, for Android and macOS. It shows your bots, each bot's chat and its sessions by project. It keeps messages in the right order, hides the tool noise, and tells you at once when a bot waits for you.

<p align="center"><img src="docs/assets/desktop.png" alt="Ortzi on the Mac: the bots, the sessions of one bot, and its chat" width="900"></p>

> [!NOTE]
> Early software, built for one person and shared as it is: no warranty ([licence](LICENSE)). There is no push notification on the phone yet. Ortzi signs in to your gateway and acts there in your name, so keep the gateway on a network that you trust.

## How it works

1. 🤖 **Bots first.** Each bot has one permanent chat and any number of sessions, grouped by project.
2. 🟣 **Needs you.** An approval or a question from any bot shows in one place. A push on the phone comes later.
3. 💬 **A calm chat.** No tool calls and no thinking blocks. A running turn shows one status line.
4. 🔌 **Stock gateway.** Ortzi speaks the gateway's own protocol. It needs no Hermes plugin, and it works next to the official apps.

## Install

You need a Hermes Agent gateway that you run yourself, and a device that can reach it. The details are in [Install](docs/install.md).

### 🖥️ Mac

For a Mac with Apple silicon.

1. Download `Ortzi-<version>-arm64.dmg` from the [latest release](https://github.com/uesteibar/ortzi/releases/latest).
2. Open it, and drag Ortzi into Applications.
3. Open Ortzi, and [connect](#connect).

The app is signed and notarised. It offers each new version by itself.

### 📱 Android

For Android 9 or later.

1. Open the [releases](https://github.com/uesteibar/ortzi/releases) on the phone, and find the newest **Ortzi for Android**.
2. Download `Ortzi-<version>.apk`, open it, and allow the install.
3. Open Ortzi, and [connect](#connect).

The app tells you when a newer release exists, and installs it when you say so.

### Connect

- **Gateway address:** the address of your gateway, for example `http://host:9119`.
- **Sign in:** the username and password of your gateway, or a session token.
- **No gateway at hand:** "Try the demo" shows the app on made-up data.

## Development

You need [just](https://just.systems) and Rust from [rustup](https://rustup.rs), which takes the version from `rust-toolchain.toml` by itself.

- ✅ `just verify`: the format check, the lints and the tests.
- 🖥️ `just desktop-dev`: the desktop UI in a browser, on made-up data.
- 📦 `just desktop-app-build` and `just android-build`: the apps, from source.

The rules for a change are in [AGENTS.md](AGENTS.md). To see the approved design, serve `docs/mocks` (`python3 -m http.server --bind 127.0.0.1 --directory docs/mocks`) and open `/r3/index.html`.

## Documents

- [Install](docs/install.md): what you need, each app, and what is not there yet
- [Product](docs/product.md): what Ortzi is, its rules and the v1 cut
- [Design](docs/design.md): the approved design
- [Architecture](docs/architecture.md): the parts and the gateway facts
- [Seam](docs/seam.md): what the core gives to the apps
- [Rig](docs/rig.md): throwaway Hermes gateways for tests, and what a real gateway does
- [Upgrading Hermes](docs/upgrade.md): check a new Hermes release before your gateway runs it
- [Releases](docs/release.md): how a release is made
- [Plan](docs/plan.md): the increments and their gates

## Licence

[MIT](LICENSE). The font and the other third-party work keep their own licences: [third-party notices](THIRD_PARTY_NOTICES.md).
