#!/usr/bin/env python3
"""Throwaway Hermes gateways for tests: ``up``, ``down``, ``status``. Stdlib only, Linux only.

Shared downloads (``src``, ``venvs``, ``tools``, ``cache`` and their locks) live in the main
checkout's ``.rig/``; each worktree keeps its own ``.rig/homes/`` and per-rig locks. No rig process
inherits the caller's environment, and nothing here reads or writes ``~/.hermes``.
"""

from __future__ import annotations

import argparse
import base64
import contextlib
import ctypes
import fcntl
import hashlib
import json
import os
import re
import secrets
import shutil
import signal
import socket
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
# Stand-ins for programs that must never be the real ones in a rig: `sudo` and a password manager.
BIN = TOOLS / "bin"
REPO = TOOLS.parents[1]
RIG = REPO / ".rig"


def _shared_rig() -> Path:
    """Shared downloads live in the main checkout's ``.rig/``; fall back to local outside Git."""
    try:
        done = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "--git-common-dir"],
            env={"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"},
            capture_output=True, text=True, check=True, stdin=subprocess.DEVNULL,
        )
    except (OSError, subprocess.CalledProcessError):
        return RIG
    common = (REPO / done.stdout.strip()).resolve()
    return common.parent / ".rig" if common.name == ".git" else RIG


SHARED_RIG = _shared_rig()
UPSTREAM = "https://github.com/NousResearch/hermes-agent"
# The commit of the latest stable release (v1.1.2). Rig tests run on that one version. A commit,
# so no rig code ever looks inside the live install.
DEFAULT_REF = "d8778557d325ba4ad5c7da02ec9717c7e7b72e66"
LIVE_GATEWAY_PORT = 9119
TAG_VAR = "ORTZI_RIG_TAG"
PR_SET_NO_NEW_PRIVS = 38
# Names a Chromium for the requests that need a page: a login to save and a one-time code. The gateway
# starts it headless with a profile in the rig's home. Without it only those two cannot be provoked.
BROWSER_VAR = "ORTZI_RIG_BROWSER"
# How many skills of `alpha` miss their key. A key that is given is stored, and not asked for again.
KEY_SKILLS = 8
EXTRAS = ("web", "mcp")
PASSWORD_AUTH = "password"
TOKEN_AUTH = "session-token"
USERNAME = "ortzi"
DEFAULT_BOT_NAME = "Harbor"
# The gateway asks for a sign-in on every bind it does not list as loopback, and it compares the
# spelling. This one it does not list, and it still listens on loopback only.
GATED_LOOPBACK = "LOCALHOST"


# --- processes ------------------------------------------------------------------------------

def start_ticks(pid):
    """Kernel start time of *pid*, or None once it is gone (or a zombie)."""
    try:
        fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    except OSError:
        return None
    return None if fields[0] == "Z" else int(fields[19])


def cmdline(pid):
    try:
        return Path(f"/proc/{pid}/cmdline").read_bytes().decode(errors="replace").split("\0")[:-1]
    except OSError:
        return []


def tagged_pids(tag):
    """Live processes that inherited this rig's tag: the only extra processes we may stop."""
    needle = f"{TAG_VAR}={tag}".encode() + b"\0"
    found = []
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit() or int(entry.name) == os.getpid():
            continue
        try:
            environ = (entry / "environ").read_bytes()
        except OSError:
            continue
        if needle in b"\0" + environ and start_ticks(int(entry.name)) is not None:
            found.append(int(entry.name))
    return found


def is_ours(record):
    """The recorded process, not a later one that reused its pid."""
    return start_ticks(record["pid"]) == record["start_ticks"]


def wait_gone(pids, timeout):
    deadline = time.monotonic() + timeout
    while pids and time.monotonic() < deadline:
        time.sleep(0.1)
        pids = [pid for pid in pids if start_ticks(pid) is not None]
    return pids


def signal_pid(pid, sig):
    with contextlib.suppress(ProcessLookupError):
        os.kill(pid, sig)


def stop(state):
    """Stop the recorded roots newest first, then any tagged child they left behind."""
    stopped = []
    for record in reversed(state.get("procs", [])):
        if not is_ours(record):
            continue
        if cmdline(record["pid"]) != record["cmdline"] and record["pid"] not in tagged_pids(state["tag"]):
            print(f"rig: pid {record['pid']} no longer looks like {record['name']}; left alone", file=sys.stderr)
            continue
        signal_pid(record["pid"], signal.SIGTERM)
        if wait_gone([record["pid"]], 10):
            signal_pid(record["pid"], signal.SIGKILL)
            wait_gone([record["pid"]], 3)
        stopped.append(record["pid"])
    strays = tagged_pids(state["tag"])
    for pid in strays:
        signal_pid(pid, signal.SIGTERM)
    for pid in wait_gone(strays, 5):
        signal_pid(pid, signal.SIGKILL)
    wait_gone(strays, 3)
    return stopped + strays


def no_new_privileges():
    """No child can gain rights from here on: the kernel ignores the setuid bit of the real `sudo`,
    which then stops before it asks for or checks a password."""
    if ctypes.CDLL(None, use_errno=True).prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0:
        raise OSError(ctypes.get_errno(), "no_new_privs")


def spawn(state, name, argv, env, cwd, logs):
    log = logs / f"{name}.log"
    with open(log, "ab") as out:
        proc = subprocess.Popen(argv, env=env, cwd=cwd, stdin=subprocess.DEVNULL, stdout=out,
                                stderr=subprocess.STDOUT, start_new_session=True, preexec_fn=no_new_privileges)
    ticks = start_ticks(proc.pid)
    if ticks is None:
        raise SystemExit(f"rig: {name} exited at once; see {log}")
    record = {"name": name, "pid": proc.pid, "start_ticks": ticks, "cmdline": argv, "log": str(log)}
    state["procs"].append(record)
    save(state)
    return record


def free_port(taken):
    while True:
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        if port != LIVE_GATEWAY_PORT and port not in taken:
            return port


def wait_listening(port, record, timeout):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if not is_ours(record):
            raise SystemExit(f"rig: {record['name']} exited before it listened; see {record['log']}")
        with socket.socket() as sock:
            if sock.connect_ex(("127.0.0.1", port)) == 0:
                return
        time.sleep(0.25)
    raise SystemExit(f"rig: {record['name']} did not listen on {port}; see {record['log']}")


# --- source and dependencies ----------------------------------------------------------------

def tool_env(**extra):
    """The environment of git and uv: nothing of the caller's, so no live Hermes path leaks in."""
    home = SHARED_RIG / "tools" / "home"
    home.mkdir(parents=True, exist_ok=True)
    return {"PATH": "/usr/bin:/bin", "HOME": str(home), "LANG": "C.UTF-8", **extra}


def run(argv, cwd=None, env=None, timeout=900):
    done = subprocess.run([str(a) for a in argv], cwd=cwd, env=env or tool_env(), capture_output=True,
                          text=True, timeout=timeout, stdin=subprocess.DEVNULL)
    if done.returncode:
        raise SystemExit(f"rig: {' '.join(map(str, argv))} failed:\n{done.stderr[-3000:]}")
    return done.stdout.strip()


def log(message):
    print(f"rig: {message}", file=sys.stderr, flush=True)


@contextlib.contextmanager
def locked(name, root=RIG):
    (root / "locks").mkdir(parents=True, exist_ok=True)
    with open(root / "locks" / f"{name}.lock", "a") as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        yield


def resolve(ref):
    """(repo, sha): our clone of upstream, fetched as far as *ref* needs."""
    repo = SHARED_RIG / "src" / "repo"
    with locked("src", SHARED_RIG):
        if not repo.exists():
            log(f"cloning {UPSTREAM}")
            repo.parent.mkdir(parents=True, exist_ok=True)
            run(["git", "clone", "--quiet", "--filter=blob:none", "--no-checkout", UPSTREAM, repo])
        try:
            sha = run(["git", "-C", repo, "rev-parse", "--verify", f"{ref}^{{commit}}"])
        except SystemExit:
            log(f"fetching {ref}")
            run(["git", "-C", repo, "fetch", "--quiet", "--tags", "origin"])
            sha = run(["git", "-C", repo, "rev-parse", "--verify", f"{ref}^{{commit}}"])
    return repo, sha


def checkout(ref):
    """(tree, sha) of our own checkout of upstream at *ref*."""
    repo, sha = resolve(ref)
    with locked("src", SHARED_RIG):
        tree = SHARED_RIG / "src" / sha[:12]
        if not (tree / ".git").exists():
            log(f"checking out {ref} ({sha[:12]})")
            run(["git", "-C", repo, "worktree", "add", "--quiet", "--detach", tree, sha])
    return tree, sha


def ensure_venv(tree, sha):
    """The checkout's own virtual environment, from its lock file."""
    venv = SHARED_RIG / "venvs" / sha[:12]
    done = venv / ".rig-synced"
    with locked(f"venv-{sha[:12]}", SHARED_RIG):
        if not done.exists():
            uv = SHARED_RIG / "tools" / "uvenv" / "bin" / "uv"
            if not uv.exists():
                with locked("tools", SHARED_RIG):
                    if not uv.exists():
                        log("installing uv into .rig/tools")
                        run(["/usr/bin/python3", "-m", "venv", uv.parents[1]])
                        run([uv.parent / "pip", "install", "--quiet", "--no-cache-dir", "uv"])
            log(f"installing dependencies of {sha[:12]}")
            extras = [arg for extra in EXTRAS for arg in ("--extra", extra)]
            run([uv, "sync", "--no-config", "--frozen", "--no-install-project", *extras,
                 "--python", "/usr/bin/python3"], cwd=tree,
                env=tool_env(UV_CACHE_DIR=str(SHARED_RIG / "cache" / "uv"), UV_PROJECT_ENVIRONMENT=str(venv),
                             UV_PYTHON_DOWNLOADS="never"))
            done.write_text(sha + "\n")
    return venv / "bin" / "python"


# --- one rig --------------------------------------------------------------------------------

def home_of(name):
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,31}", name):
        raise SystemExit("rig: a rig name is lower case letters, digits and dashes")
    return RIG / "homes" / name


def load(name):
    path = home_of(name) / "rig.json"
    return json.loads(path.read_text()) if path.exists() else None


def save(state):
    path = Path(state["home"]) / "rig.json"
    temp = path.with_suffix(".tmp")
    temp.write_text(json.dumps(state, indent=1))
    temp.chmod(0o600)
    temp.replace(path)


def alive(state):
    return bool(state) and bool(state.get("ready")) and all(is_ours(r) for r in state["procs"])


# Speech-to-text with no model and no network: the words of a voice note are the bytes of its
# audio, so a test chooses them.
STT_AS_TEXT = """stt:
  provider: rig
  providers:
    rig:
      type: command
      command: "cp {input_path} {output_path}"
"""
STT_OFF = """stt:
  enabled: false
"""


def config_yaml(model_port, workspace, stt=STT_OFF):
    """A rig profile's config: the loopback fake model, manual approvals, nothing that calls out.
    The one password manager is the stand-in, named by its path."""
    return stt + f"""model:
  provider: custom
  base_url: http://127.0.0.1:{model_port}/v1
  api_key: fake
  default: fake-model
  context_length: 131072
agent:
  api_max_retries: 1
approvals:
  mode: manual
auxiliary:
  title_generation:
    enabled: false
gateway:
  multiplex_profiles: true
terminal:
  cwd: {workspace}
vault:
  onepassword:
    enabled: false
  bitwarden:
    binary_path: {BIN / "bw"}
nous:
  guest: false
telemetry:
  shared_metrics:
    enabled: false
    send: false
    offer_version: 2
"""


# A skill that lacks its key: opening it makes Hermes ask for the value.
KEY_SKILL = """---
name: rig-key-{number}
description: A skill of the rig that needs an API key.
required_environment_variables:
  - name: RIG_EXAMPLE_API_KEY_{number}
---
Nothing to do.
"""


def basic_auth_yaml(username, password):
    """``dashboard.basic_auth`` as ``hermes webapp password`` writes it."""
    salt = secrets.token_bytes(16)
    derived = hashlib.scrypt(password.encode(), salt=salt, n=2**14, r=8, p=1, dklen=32)
    password_hash = "$".join(["scrypt", "16384", "8", "1", base64.b64encode(salt).decode(),
                              base64.b64encode(derived).decode()])
    return f"""dashboard:
  basic_auth:
    username: "{username}"
    password_hash: "{password_hash}"
    secret: "{secrets.token_urlsafe(32)}"
"""


def gateway_env(state, tree, python):
    home = Path(state["home"])
    box = home / "os"
    dirs = {key: box / key for key in ("home", "config", "state", "cache", "data", "run", "locks", "tmp")}
    for path in dirs.values():
        path.mkdir(parents=True, exist_ok=True)
    dirs["run"].chmod(0o700)
    # Outbound HTTP goes to a dead loopback port: a rig can reach its fake model and nothing else.
    dead = "http://127.0.0.1:9"
    # Both the worktree's `.rig` and the shared `.rig` sit inside Git checkouts; git must not
    # discover either repository from inside them.
    ceilings = [str(RIG)]
    if SHARED_RIG != RIG:
        ceilings.append(str(SHARED_RIG))
    return {
        "HOME": str(dirs["home"]), "HERMES_HOME": str(home), "HERMES_RUNTIME_DIR": str(SHARED_RIG / "tools" / "pm"),
        "HERMES_GATEWAY_LOCK_DIR": str(dirs["locks"]), "TMPDIR": str(dirs["tmp"]),
        "XDG_CONFIG_HOME": str(dirs["config"]), "XDG_STATE_HOME": str(dirs["state"]),
        "XDG_CACHE_HOME": str(dirs["cache"]), "XDG_DATA_HOME": str(dirs["data"]),
        "XDG_RUNTIME_DIR": str(dirs["run"]), "PATH": f"{BIN}:{python.parent}:/usr/bin:/bin", "LANG": "C.UTF-8",
        "PYTHONPATH": str(tree), "PYTHONDONTWRITEBYTECODE": "1",
        "GIT_CEILING_DIRECTORIES": os.pathsep.join(ceilings),
        "HTTP_PROXY": dead, "HTTPS_PROXY": dead, "http_proxy": dead, "https_proxy": dead,
        "NO_PROXY": "127.0.0.1,localhost,::1", "no_proxy": "127.0.0.1,localhost,::1",
        "HERMES_DASHBOARD_SESSION_TOKEN": state["token"], TAG_VAR: state["tag"],
    }


def summary(state):
    keys = ("name", "ref", "sha", "version", "http_url", "ws_url", "auth", "home")
    return {**{k: state[k] for k in keys}, "pids": {r["name"]: r["pid"] for r in state["procs"]}}


def gateway_version(state):
    # A public path: a rig with password sign-in refuses the token and answers all the same.
    request = urllib.request.Request(state["http_url"] + "/api/status",
                                     headers={"Authorization": f"Bearer {state['token']}"})
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(request, timeout=30) as response:
        return json.load(response).get("version") or "unknown"


def up(name, ref, sign_in=""):
    home = home_of(name)
    with locked(f"rig-{name}"):
        old = load(name)
        if alive(old):
            if ref and ref != old["ref"]:
                raise SystemExit(f"rig: {name} runs {old['ref']}; `down` it before switching to {ref}")
            if sign_in == PASSWORD_AUTH and old["auth"]["type"] != PASSWORD_AUTH:
                raise SystemExit(f"rig: {name} runs with a token; `down` it before asking for a password")
            return summary(old)
        if old:
            stop(old)
        if home.exists():
            # A home is throwaway: start each run from a clean one.
            shutil.rmtree(home)
        ref = ref or DEFAULT_REF
        tree, sha = checkout(ref)
        python = ensure_venv(tree, sha)
        home.mkdir(parents=True)
        workspace = home / "workspace"
        workspace.mkdir()
        # Hermes reads AGENTS.md and friends from the nearest folder holding `.git` down to the
        # cwd. An empty one stops it at the rig's home; git itself ignores an empty `.git`.
        (home / ".git").mkdir()
        taken = {port for other in states() for port in other.get("ports", [])}
        model_port = free_port(taken)
        web_port = free_port(taken | {model_port})
        state = {"name": name, "ref": ref, "sha": sha, "version": None, "home": str(home), "tree": str(tree),
                 "python": str(python), "workspace": str(workspace), "ports": [model_port, web_port],
                 "http_url": f"http://127.0.0.1:{web_port}", "ws_url": f"ws://127.0.0.1:{web_port}/api/ws",
                 "token": secrets.token_hex(24), "tag": secrets.token_hex(8), "procs": [], "ready": False}
        if sign_in == PASSWORD_AUTH:
            state["auth"] = {"type": PASSWORD_AUTH, "username": USERNAME, "password": secrets.token_urlsafe(18),
                             "http": "Authorization: Bearer <access_token of the native sign-in>",
                             "ws": "subprotocols hermes-gateway-v1, hermes-gateway-ticket.<ticket>"}
        else:
            state["auth"] = {"type": TOKEN_AUTH, "token": state["token"],
                             "http": "Authorization: Bearer <token>", "ws": "?token=<token>"}
        save(state)
        try:
            start(state, tree, python, model_port, web_port)
        except BaseException:
            log(f"start failed; logs are in {home / 'logs'}")
            stop(state)
            raise
        return summary(state)


def start_model(state, env, model_port):
    home = Path(state["home"])
    logs = home / "rig-logs"
    fake = spawn(state, "fake-model",
                 [state["python"], str(TOOLS / "fake_model.py"), str(model_port), str(logs / "model-requests.jsonl")],
                 env, home, logs)
    wait_listening(model_port, fake, 20)


def start_gateway(state, env, web_port):
    home = Path(state["home"])
    logs = home / "rig-logs"
    host = GATED_LOOPBACK if state["auth"]["type"] == PASSWORD_AUTH else "127.0.0.1"
    cli = [state["python"], "-m", "hermes_cli.main"]
    log("starting the gateway")
    spawn(state, "gateway", [*cli, "gateway", "run", "--force"], env, home, logs)
    serve = spawn(state, "serve", [*cli, "serve", "--isolated", "--skip-build", "--host", host,
                                   "--port", str(web_port)], env, home, logs)
    wait_listening(web_port, serve, 180)


def start(state, tree, python, model_port, web_port):
    home, env = Path(state["home"]), gateway_env(state, tree, python)
    logs = home / "rig-logs"
    logs.mkdir()
    config = config_yaml(model_port, state["workspace"])
    if state["auth"]["type"] == PASSWORD_AUTH:
        config += basic_auth_yaml(state["auth"]["username"], state["auth"]["password"])
    program = os.environ.get(BROWSER_VAR)
    browser = f"browser:\n  executable_path: {program}\n" if program else ""
    (home / "config.yaml").write_text(config)
    # The default profile is the rig's home. It has a name of its own, as after `profile rename`.
    (home / "profile.yaml").write_text(f"display_name: {DEFAULT_BOT_NAME}\n")
    cli = [str(python), "-m", "hermes_cli.main"]
    start_model(state, env, model_port)
    log("creating the bots")
    for bot, stt in (("alpha", STT_AS_TEXT), ("beta", STT_OFF)):
        run([*cli, "profile", "create", bot, "--no-alias", "--no-skills"], cwd=home, env=env, timeout=120)
        (home / "profiles" / bot / "config.yaml").write_text(config_yaml(model_port, state["workspace"], stt) + browser)
        # The official apps mark their bots so; the gateway then lets a bot chat message another bot.
        (home / "profiles" / bot / "profile.yaml").write_text("ui_meta:\n  hermes-bots: {}\n")
    for number in range(1, KEY_SKILLS + 1):
        skill = home / "profiles" / "alpha" / "skills" / f"rig-key-{number}"
        skill.mkdir(parents=True)
        (skill / "SKILL.md").write_text(KEY_SKILL.format(number=number))
    start_gateway(state, env, web_port)
    log("seeding")
    run([python, TOOLS / "seed.py", state["name"]], env=env, cwd=home, timeout=300)
    state["version"] = gateway_version(state)
    state["ready"] = True
    save(state)


def restart(name):
    """Stop a rig's processes and start them again on the same home, as an operator's restart does."""
    with locked(f"rig-{name}"):
        state = load(name)
        if not alive(state):
            raise SystemExit(f"rig: {name} is not up")
        stop(state)
        state["procs"], state["ready"] = [], False
        save(state)
        model_port, web_port = state["ports"]
        env = gateway_env(state, Path(state["tree"]), Path(state["python"]))
        start_model(state, env, model_port)
        start_gateway(state, env, web_port)
        state["ready"] = True
        save(state)
        return summary(state)


# What the made-up providers have left at first: label, percent used, minutes to the reset, scope.
PLANS = {
    "made-up-aster": [["Current session", 37, 170, "account"], ["Current week", 61, 5000, "account"],
                      ["Large week", 88, 5000, "model"]],
    "made-up-birch": [["Session", 4, 290, "account"], ["Weekly", 100, 1500, "account"]],
    # Its read fails.
    "made-up-cedar": None,
}


def plans(name):
    """Give `alpha` and `beta` the made-up providers: one login of Aster for both, two accounts of Birch for `alpha`."""
    state = load(name)
    if not alive(state):
        raise SystemExit(f"rig: {name} is not up")
    home = Path(state["home"])
    (home / "made-up-plans.json").write_text(json.dumps(PLANS))
    for bot in ("alpha", "beta"):
        profile = home / "profiles" / bot
        shutil.copytree(TOOLS / "made_up_plans", profile / "plugins" / "model-providers" / "made-up-plans")
        with open(profile / ".env", "a") as env:
            env.write("MADE_UP_ASTER_API_KEY=made-up\nMADE_UP_CEDAR_API_KEY=made-up\n")
    accounts = [{"id": f"made-up-{label.lower()}", "label": label, "auth_type": "api_key", "priority": priority,
                 "source": "manual", "access_token": f"made-up-{label}", "base_url": "http://127.0.0.1:9/v1"}
                for priority, label in enumerate(("Work", "Home"))]
    # As `hermes auth add` writes it. A rig has no other login.
    store = {"version": 1, "providers": {}, "credential_pool": {"made-up-birch": accounts}}
    (home / "profiles" / "alpha" / "auth.json").write_text(json.dumps(store))
    return restart(name)


def states():
    return [json.loads(p.read_text()) for p in sorted((RIG / "homes").glob("*/rig.json"))]


def down(name):
    with locked(f"rig-{name}"):
        state = load(name)
        if not state:
            raise SystemExit(f"rig: no rig named {name}")
        stopped = stop(state)
        left = tagged_pids(state["tag"])
        state["ready"] = False
        save(state)
        return {"name": name, "stopped": stopped, "left": left}


def status():
    for state in states():
        live = [r["name"] for r in state["procs"] if is_ours(r)]
        word = "up" if alive(state) else ("partial" if live else "down")
        print(f"{state['name']}\t{word}\t{state['version'] or '-'}\t{state['sha'][:12]}\t{state['http_url']}\t"
              f"pids={','.join(str(r['pid']) for r in state['procs'] if is_ours(r)) or '-'}")


def long(name, turns, title):
    """A long conversation in a running rig (``long.py``)."""
    with locked(f"rig-{name}"):
        state = load(name)
        if not alive(state):
            raise SystemExit(f"rig: {name} is not up")
        return run([state["python"], TOOLS / "long.py", name, turns, *([title] if title else [])],
                   env=tool_env(), timeout=3600)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    up_parser = sub.add_parser("up")
    up_parser.add_argument("name")
    up_parser.add_argument("ref", nargs="?", default="")
    up_parser.add_argument("sign_in", nargs="?", default="", choices=["", PASSWORD_AUTH])
    sub.add_parser("restart").add_argument("name")
    sub.add_parser("plans").add_argument("name")
    sub.add_parser("down").add_argument("name")
    sub.add_parser("status")
    long_parser = sub.add_parser("long")
    long_parser.add_argument("name")
    long_parser.add_argument("turns", nargs="?", type=int, default=120)
    long_parser.add_argument("title", nargs="?", default="")
    args = parser.parse_args()
    if args.command == "up":
        if args.ref == PASSWORD_AUTH:
            args.ref, args.sign_in = "", PASSWORD_AUTH
        print(json.dumps(up(args.name, args.ref, args.sign_in)))
    elif args.command == "restart":
        print(json.dumps(restart(args.name)))
    elif args.command == "plans":
        print(json.dumps(plans(args.name)))
    elif args.command == "down":
        print(json.dumps(down(args.name)))
    elif args.command == "long":
        print(long(args.name, args.turns, args.title))
    else:
        status()


if __name__ == "__main__":
    main()
