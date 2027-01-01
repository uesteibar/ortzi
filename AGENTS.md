# Ortzi: rules for every agent

An opinionated client for a self-hosted Hermes Agent gateway, on Android and macOS. One person owns it and uses it all day.

## Read when relevant

- `docs/product.md`: the product contract. If your task seems to need a change to it, stop and tell the PM.
- UI: your screen's section of `docs/design.md`, its mocks (`docs/mocks/r4/` look, `r3/` screens and flows) and `docs/decisions/`.
- Core, gateway or bridge: `docs/architecture.md`, `docs/seam.md`. Rigs: `docs/rig.md`. Releases: `docs/release.md`.
- Tests of the core or the phone: `.claude/skills/testing/SKILL.md`. In short: each test goes in the lowest layer that proves it (core, unit, Robolectric), and the emulator keeps only the critical path, the common happy cases and what needs a real device.

## Rules

- Stock gateway only, no Hermes plugin or upstream change: Ortzi must run on any unchanged Hermes.
- Test against your own rig (`just rig-up`), never the live Hermes (`~/.hermes`, port 9119, a gateway you did not start): it runs the owner's bots. Reading the Hermes source is fine; profile data and credentials are not.
- `python3` on this host's `PATH` can be the live Hermes's: use `/usr/bin/python3` or your own venv.
- Protocol and ordering logic live in the core and shells draw view models, so both apps behave the same.
- The design is binding: values from `docs/mocks/r4/tokens.css`; mock code is a reference, not code to copy. Fill a design gap with the smallest fit and name it in your report: the owner approves looks.
- No gateway or relay address in code; it comes from configuration.
- Do not copy code from the official Hermes apps (licence); reading them is fine.
- Write decisions to `docs/decisions/<topic>.md`, not `docs/decisions.md`: parallel branches conflict there.
- While you work, run only the tests you write or break. When done, run `just verify` once, plus: `core/src/gateway/` → `just core-rig-test`; `desktop/app/` → `just desktop-app-check`; `desktop/ui/` → the e2e specs of your screens; `android/` → `just android-test`, and emulator tests only where the testing skill says.
- Whole phone, rig and e2e suites and stress runs are for releases, a failed test or speed work, not each pull request: they take hours.
- Prove the result where a user touches it (CLI on a rig, real input in a browser, real touch on the emulator), with commands and output.
- Commit each part when its tests pass. Do not push `main` or merge: the PM does that.
- Rigs, emulators and dev servers are per worktree: stop yours (`just worktree-rm <name>` stops its rigs and emulator).
- This repository is public: made-up data only, no private issue keys, hostnames or home paths, and check each picture yourself. If something private is already pushed, stop and tell the PM; do not rewrite history.
