# Ortzi

*An opinionated Hermes client: your bots, your sessions, and nothing else.*

Ortzi is a client app for a self-hosted Hermes Agent gateway, for Android and macOS. It shows your bots, each bot's chat and its sessions by project. It keeps messages in the right order, hides the tool noise, and tells you at once when a bot waits for you.

> [!NOTE]
> A proof of concept, built for one person. The design is approved, and the build follows `docs/plan.md`. There are no releases yet.

## How it works

1. 🤖 **Bots first.** Each bot has one permanent chat and any number of sessions, grouped by project.
2. 🟣 **Needs you.** An approval or a question from any bot shows in one place. A push on the phone comes later.
3. 💬 **A calm chat.** No tool calls and no thinking blocks. A running turn shows one status line.
4. 🔌 **Stock gateway.** Ortzi speaks the gateway's own protocol. It needs no Hermes plugin, and it works next to the official apps.

## See the design

```sh
python3 -m http.server --bind 127.0.0.1 --directory docs/mocks
```

- 🖥️ Desktop: `/r3/b/index.html`
- 📱 Phone: `/r3/a/index.html` in a window of phone width
- 🗂️ Every screen on one page: `/r3/index.html`

To build from source you need Rust 1.99.1 from [rustup](https://rustup.rs), which takes the version from `rust-toolchain.toml` by itself.

## Documents

- [Product](docs/product.md): what Ortzi is, its rules and the v1 cut
- [Design](docs/design.md): the approved design
- [Architecture](docs/architecture.md): the parts and the gateway facts
- [Plan](docs/plan.md): the increments and their gates
- [Seam](docs/seam.md): what the core gives to the apps
- [Rig](docs/rig.md): throwaway Hermes gateways for tests, and what a real gateway does

## Licence

[MIT](LICENSE). The font and the other third-party work keep their own licences: [third-party notices](THIRD_PARTY_NOTICES.md).
