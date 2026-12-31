# Ortzi · rules for every agent

Ortzi is an opinionated client app for a self-hosted Hermes Agent gateway, for Android and macOS. One person owns it and uses it all day. The repository is public and open source: see the rule on private details below.

## Read first

1. `docs/product.md`: what Ortzi is, its rules and the v1 cut.
2. `docs/design.md`: the approved design. The mocks are in `docs/mocks/r4/` (the look, the signs, the components) and `docs/mocks/r3/` (the screens and the flows).
3. `docs/architecture.md`: the parts, the gateway facts and the rules of the core.
4. Your brief.

`docs/plan.md` is the order of the build. The shaping record, the research and the working files of the build are kept outside this repository.

## Rules

- **The product contract is `docs/product.md`.** Do not widen it. If your task seems to need a change to it, stop and tell the PM.
- **Stock gateway only.** Use the gateway's own protocol. No Hermes plugin, no change to Hermes, nothing that needs upstream to accept something.
- **Never touch the live Hermes.** Do not write, run or restart anything under `~/.hermes`, and do not connect to a Hermes gateway that you did not start as a rig. Port 9119 is never yours. Test against a rig gateway. You may read the Hermes source in `~/.hermes/hermes-agent`. Never read a profile's data, configuration or credentials.
- **`python3` on this machine's `PATH` is the live Hermes.** Use `/usr/bin/python3`, or a virtual environment of your own.
- **No secrets.** Do not read, print or copy a credential. Do not put one in the repository, a log, a fixture or a picture.
- **This repository is public and open source.** Everything that you commit or post can be read by anyone, and stays in the history. Keep personal and private details out of the code, the tests, the fixtures, the documents, the commit messages, the branch names and the pull requests:
  - no home folder paths, user names, host names or network addresses of a real machine;
  - no names of real people, and no names or content of real bots, projects, sessions or messages;
  - no keys of a private issue tracker, and no links to a private service;
  - no picture of a real gateway or a real conversation. Take pictures from the fixture or from a rig only.
  - Test data is made up. Never copy it from a real gateway.
  - Before you push, read your own diff, commit messages and pull request text for the above. If something private is already pushed, stop and tell the PM. Do not rewrite the history yourself.
- **All protocol and ordering logic lives in the core.** A shell draws view models and sends intents.
- **The design is binding.** Take values from `docs/mocks/r4/tokens.css`. White and neutral greys, magenta only for "needs you", calm motion. The mock code is a reference, not code to copy.
- **A design gap is not yours to fill in silence.** Use the smallest design that fits `docs/design.md`, and name it in your report.
- **No address in code.** The gateway address and the relay address come from configuration.
- **Do not copy code from the official Hermes apps.** Reading them is fine.

## Work

- Work only in your worktree and on your branch. One task is one pull request.
- Keep the change as small as the outcome allows. No speculative layers.
- Test what matters: behaviour, order, regressions. Do not test constants or the framework.
- Write new design or build decisions to `docs/decisions/<branch-or-topic>.md` (do not append to `docs/decisions.md`).
- Commit each part when its tests pass. Do not push `main`. Do not merge.
- Prove your result at the boundary a user or a client touches: the CLI against a rig, real input in a browser, real touch on the emulator. Give the commands and their real output.
- Report: what changed, the checks and what they returned, what is not done, and how to exercise the result.

## Commands

- `just verify`: format check, clippy with warnings as errors, tests (they fail when the generated TypeScript types are stale) and Kotlin binding generation. Run it before you report.
- `just bindings`: rewrite `core/bindings/ts/` after a change to the public types.
- `just kotlin`: prove that the Kotlin bindings generate.
- `just worktree <name> [base]`: fetch, branch `<name>` from `origin/main` (or `base`) in `worktrees/<name>`, and seed build output from the warmest idle worktree.
- `just worktree-rm <name> [force]`: stop that worktree's rigs and emulator, then remove the worktree and its branch (refuses dirty or unpushed work unless `force` is given).
- `just android-emulator` / `just android-emulator-stop`: start or stop this worktree's own read-only emulator on a free port (saved in `.emulator`; `android-install`, `android-shot` and `android-rig-test` use it automatically).
- `just rig-up <name> [ref]`, `just rig-smoke <name>`, `just rig-status`, `just rig-down <name>`: throwaway Hermes gateways (`docs/rig.md`). Downloads are shared in the main checkout's `.rig/`; homes stay in your worktree so rig names do not collide across worktrees. Stop yours when you finish.
- `just desktop-dev [port]`: start the dev bridge and Vite on free ports (or `port`) and print the page URL.
- `cargo run -p ortzi-cli -- roster --json` and `-- conversation <id> --json`: the fixture backend in the terminal.
- `cargo run -p ortzi-cli -- serve --port 8787`: the dev bridge for the desktop UI and for tests. The protocol is in `docs/seam.md`.
