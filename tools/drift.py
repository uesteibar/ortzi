"""Does Ortzi still work with a release of Hermes? `just drift [ref]`, described in docs/upgrade.md.

Exit code 0: nothing that Ortzi uses changed and every suite that ran passed. 1: it did not.
2: the check could not be made. With --weekly, a release with a committed result is also 0.
"""

import argparse
import hashlib
import json
import re
import subprocess
import sys
from datetime import date
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(REPO / "contract"), str(REPO / "tools" / "rig")]

import diff  # noqa: E402
import rig  # noqa: E402

CONTRACT = REPO / "contract" / "gateway-contract.openrpc.json"
PIN = REPO / "contract" / "pin.json"
RESULTS = REPO / "docs" / "drift"
# Where upstream keeps the contract in its own tree.
UPSTREAM_CONTRACT = "apps/shared/src/gateway-contract.openrpc.json"
# Releases are tags like v1.1.2. Upstream also has older tags named by date (v2026.9.24), which
# would sort above every release.
RELEASE_TAG = re.compile(r"v(\d{1,3})\.(\d+)\.(\d+)")
# The live suites, each a recipe of the justfile that takes the version. Android needs an emulator.
SUITES = {"core": "core-rig-test", "desktop": "desktop-rig-e2e"}
CHOICES = {"all": ("core", "desktop"), "core": ("core",), "none": ()}
PASSED, FAILED, NOT_RUN = "passed", "failed", "not run"


def newest_release():
    listed = rig.run(["git", "ls-remote", "--tags", "--refs", rig.UPSTREAM])
    tags = [line.split("refs/tags/", 1)[1] for line in listed.splitlines()]
    releases = [match for match in map(RELEASE_TAG.fullmatch, tags) if match]
    if not releases:
        raise diff.DriftError("upstream has no release tag like v1.2.3")
    return max(releases, key=lambda match: tuple(map(int, match.groups())))[0]


def contract_at(ref):
    """(commit, bytes of the contract file) of upstream at *ref*."""
    repo, sha = rig.resolve(ref)
    shown = subprocess.run(["git", "-C", repo, "show", f"{sha}:{UPSTREAM_CONTRACT}"],
                           capture_output=True, check=False, timeout=900, env=rig.tool_env())
    if shown.returncode:
        raise diff.DriftError(f"no {UPSTREAM_CONTRACT} at {ref}: upstream moved the contract, "
                              f"or the download failed\n{shown.stderr.decode(errors='replace')}")
    return sha, shown.stdout


def pinned():
    pin = json.loads(PIN.read_text())
    content = CONTRACT.read_bytes()
    if hashlib.sha256(content).hexdigest() != pin["sha256"]:
        raise diff.DriftError("the pinned contract does not match its hash in contract/pin.json: "
                              "move the pin with `just drift --pin <ref>`, not by hand")
    return pin, json.loads(content)


def move_pin(ref):
    sha, content = contract_at(ref)
    pin = {"release": ref.removeprefix("v"), "commit": sha,
           "sha256": hashlib.sha256(content).hexdigest()}
    CONTRACT.write_bytes(content)
    PIN.write_text(json.dumps(pin, indent=2) + "\n")
    print(f"The pin is now {ref} ({sha[:12]}).\n"
          f"For the rig default, set DEFAULT_REF in tools/rig/rig.py to:\n  {sha}")


def run_suite(recipe, sha):
    rig.log(f"just {recipe} {sha[:12]}")
    done = subprocess.run(["just", recipe, sha], cwd=REPO, check=False)
    return PASSED if done.returncode == 0 else FAILED


def summary(version, sha, pin, verdict, suites):
    ran = [result for result in suites.values() if result != NOT_RUN]
    if FAILED in ran:
        outcome = "a fix first: a suite failed"
    elif verdict == diff.USED_CHANGED:
        outcome = "read the diff: something Ortzi uses changed"
    elif len(ran) < len(suites):
        outcome = "not the whole check: not every suite ran"
    else:
        outcome = "Ortzi works with it"
    lines = [f"- Hermes: {version} ({sha[:12]})",
             f"- Pin: {pin['release']} ({pin['commit'][:12]})",
             f"- Contract: {verdict}",
             *(f"- `just {SUITES[name]}`: {result}" for name, result in suites.items()),
             f"- Result: {outcome}"]
    return "\n".join(lines)


def recorded(ref):
    """One line about the result that somebody committed for the release *ref*, or None."""
    path = RESULTS / f"{ref.removeprefix('v')}.md"
    if not (RELEASE_TAG.fullmatch(ref) and path.exists()):
        return None
    found = dict(re.findall(r"^- (Contract|Result): (.+)$", path.read_text(), re.M))
    return (f"Hermes {ref} was looked at ({path.relative_to(REPO)}): "
            f"contract {found.get('Contract', 'not recorded')}; "
            f"{found.get('Result', 'no result recorded')}")


def check(ref, which, weekly=False):
    """*weekly*: the scheduled run, which only asks about a release that nobody has looked at."""
    ref = ref or newest_release()
    if weekly and (line := recorded(ref)):
        print(line)
        return 0
    pin, old = pinned()
    # A tag names the result file. Anything else is named by its commit.
    sha, content = contract_at(ref)
    version = ref.removeprefix("v") if RELEASE_TAG.fullmatch(ref) else sha[:12]
    result = diff.compare(old, json.loads(content), *diff.used_names(diff.WIRE.read_text()))
    report = result.render()
    print(f"{report}\n", flush=True)

    suites = dict.fromkeys(SUITES, NOT_RUN)
    for name in CHOICES[which]:
        suites[name] = run_suite(SUITES[name], sha)

    block = summary(version, sha, pin, result.verdict, suites)
    print(f"\n## Drift check\n\n{block}")
    # Only the whole check is history worth keeping.
    if which == "all":
        RESULTS.mkdir(exist_ok=True)
        path = RESULTS / f"{version}.md"
        path.write_text(f"# Hermes {version}\n\nChecked on {date.today().isoformat()}.\n\n"
                        f"{block}\n\n## Contract against the pin\n\n{report}\n")
        print(f"\nWritten to {path.relative_to(REPO)}")
    red = result.verdict == diff.USED_CHANGED or FAILED in suites.values()
    if red and weekly:
        print(f"\nNobody has looked at Hermes {ref}: run `just drift {ref}` and commit the result.")
    return 1 if red else 0


def main():
    parser = argparse.ArgumentParser(prog="just drift", description=__doc__.split("\n")[0])
    parser.add_argument("ref", nargs="?", help="a release tag or a commit of Hermes "
                        "(default: the newest release)")
    parser.add_argument("--suites", choices=CHOICES, default="all",
                        help="which live suites to run (none: the contract only)")
    parser.add_argument("--weekly", action="store_true",
                        help="pass a release whose result is already in docs/drift/")
    parser.add_argument("--pin", action="store_true",
                        help="write the contract of <ref> as the new pin, and check nothing")
    args = parser.parse_args()
    if args.pin and not args.ref:
        parser.error("--pin needs a ref")
    try:
        if args.pin:
            move_pin(args.ref)
            return 0
        return check(args.ref, args.suites, args.weekly)
    except (diff.DriftError, OSError, ValueError, KeyError) as error:
        print(f"drift: {error}", file=sys.stderr)
    except SystemExit as error:  # what the rig raises when a command fails
        print(f"drift: {error}", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
