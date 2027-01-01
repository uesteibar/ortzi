# Upgrading Hermes

Check a new release before your gateway runs it. The app of the day before keeps working until you
upgrade the gateway: the check changes no installed app and uses only throwaway rigs.

## 1. Check

- `just drift` checks the newest release. `just drift v1.2.0` checks that one.
- It needs Linux, what a rig needs (`docs/rig.md`) and, for the desktop suite, what
  `just desktop-rig-e2e` needs. The core suite needs the same Chromium, for a login and a code. The
  scheduled run has none, and says that those two are not proven.
- It compares the release's gateway contract with the pinned one (`contract/`), then runs
  `just core-rig-test` and `just desktop-rig-e2e` on rigs at that release.
- It writes `docs/drift/<version>.md`. Commit it.
- A scheduled workflow (`drift`) looks at the newest release every week. It is red only for a
  release that nobody has looked at: it has no `docs/drift/<version>.md`, and something Ortzi uses
  changed or the core suite failed. A red run means: run `just drift <tag>` and commit the result.
- Once that file is committed, the weekly run passes for that release and prints the recorded
  verdict, whatever it is. A release that changes nothing Ortzi uses passes without a file.

## 2. Read the summary

- **Ortzi works with it** (exit 0): upgrade your gateway when you like, then move the pin.
- **A fix first: a suite failed:** do not upgrade. Fix Ortzi on a branch, then run `just drift` again.
  A suite that could not start (a missing library, no network) also counts as failed: read its output.
- **Read the diff: something Ortzi uses changed:** read "Used by Ortzi" in the result file.
  - Only `+` lines that are optional, and the suites passed: Ortzi ignores what it does not know.
    Upgrade, then move the pin.
  - A `-` or `~` line, a new `required` parameter, or a removed method or event: look up what Ortzi
    does with it in `core/src/gateway/`. Fix first if it matters.
- **Contract: changed, nothing used** and **same** need nothing from you.

## What the check cannot see

- The contract file does not list every event that Ortzi reads; the result names them. It does not
  cover the REST routes either. Only the suites prove these, and only as far as their scenarios go.
- A change of behaviour with the same shape shows only if a suite meets it.
- The Android app is not run: it needs an emulator. It talks to the gateway through the same core.

## 3. Move the rig default and the pin

The rig default is the latest stable release: rig tests run on that one version. The pin says what
your gateway runs, so move it when your gateway runs the new release.

- `just drift --pin v1.2.0` writes the contract and `contract/pin.json`, and prints the commit.
- For a new stable release, set `DEFAULT_REF` in `tools/rig/rig.py` to its commit and correct the
  comment above it.
- In `docs/rig.md`, correct the line that names the default.
- To keep a recording of the new release: `just rig-up fixtures`, `just rig-smoke fixtures`,
  `just rig-down fixtures`. It writes `fixtures/<version>/`.
- `just verify`, then `just drift v1.2.0`: the contract is now `same`.
- Open a pull request.
