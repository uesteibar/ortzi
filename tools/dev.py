#!/usr/bin/env python3
"""Worktree lifecycle, per-worktree Android emulator, and free-port helper. Stdlib only."""

from __future__ import annotations

import argparse, contextlib, fcntl, filecmp, json, os, re, shutil, signal, socket, subprocess, sys, tempfile, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "rig"))
import rig  # noqa: E402

REPO, MAIN = rig.REPO, rig.SHARED_RIG.parent
OWN_CRATES = ("ortzi-core", "ortzi-cli", "ortzi-desktop")
SKIP_EMU_PORTS = {5580, 5592}
SKIP_TARGET_DIRS = {"incremental", "examples", "doc", "tmp", "package"}


def git(root: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    done = subprocess.run(["git", "-C", str(root), *args], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if check and done.returncode:
        raise SystemExit(f"git {' '.join(args)} failed:\n{(done.stderr or done.stdout).strip()}")
    return done


def wt_path(name: str) -> Path:
    if not name or "/" in name or ".." in name:
        raise SystemExit(f"worktree: invalid name {name!r} (single path segment only)")
    return MAIN / "worktrees" / name

def list_worktrees() -> list[Path]:
    return [Path(l[9:]).resolve() for l in git(MAIN, "worktree", "list", "--porcelain").stdout.splitlines() if l.startswith("worktree ")]

def can_reflink(dest: Path) -> bool:
    p1, p2 = dest / f".ortzi-probe.{os.getpid()}", dest / f".ortzi-probe.{os.getpid()}.2"
    try:
        p1.touch()
        return subprocess.run(["cp", "--reflink=always", str(p1), str(p2)], stderr=subprocess.DEVNULL).returncode == 0
    finally:
        p1.unlink(missing_ok=True); p2.unlink(missing_ok=True)

def reflink_copy(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cp", "-a", "--reflink=always", str(src), str(dst)], check=True)


def profile_dirs(target: Path) -> list[Path]:
    found: list[Path] = []
    for e in sorted(target.iterdir()) if target.is_dir() else ():
        if e.is_dir() and e.name in ("debug", "release") and (e / "deps").is_dir():
            found.append(e)
        elif e.is_dir() and not e.name.startswith((".", "flycheck")) and e.name not in SKIP_TARGET_DIRS:
            found.extend(e / s for s in ("debug", "release") if (e / s / "deps").is_dir())
    return found


def prune_own(prof_dst: Path) -> None:
    hashes: set[str] = set()
    for folder, collect in ((".fingerprint", True), ("build", False)):
        if (d := prof_dst / folder).is_dir():
            for e in list(d.iterdir()):
                if pkg := next((p for p in OWN_CRATES if e.name.startswith(f"{p}-")), None):
                    if collect:
                        hashes.add(e.name[len(pkg) + 1:])
                    shutil.rmtree(e, ignore_errors=True)
    if not (deps := prof_dst / "deps").is_dir():
        return
    unhashed = ("libortzi_core.", "ortzi_core.", "libortzi_desktop.", "ortzi_desktop.", "ortzi.")
    with os.scandir(deps) as it:
        for e in it:
            base = e.name.split(".", 1)[0]
            if e.name.startswith(unhashed) or ("-" in base and base.rsplit("-", 1)[1] in hashes):
                with contextlib.suppress(OSError):
                    shutil.rmtree(e.path) if e.is_dir(follow_symlinks=False) else os.unlink(e.path)


def seed_cargo(trees: list[Path], dest: Path, lock_rel: str, target_rel: str) -> str | None:
    toml_rel = str(Path(lock_rel).with_name("Cargo.toml"))
    dest_lock, dest_toml = dest / lock_rel, dest / toml_rel
    ranked: list[tuple[int, int, float, Path]] = []
    for wt in trees:
        profs = profile_dirs(wt / target_rel)
        if not any(any(e.name.endswith((".rlib", ".rmeta")) for e in os.scandir(p / "deps")) for p in profs):
            continue
        same_lock = int((wt / lock_rel).is_file() and dest_lock.is_file()
                        and filecmp.cmp(wt / lock_rel, dest_lock, shallow=False))
        same_toml = int((wt / toml_rel).is_file() and dest_toml.is_file()
                        and filecmp.cmp(wt / toml_rel, dest_toml, shallow=False))
        mtime = max((p / "deps").stat().st_mtime for p in profs)
        ranked.append((same_lock, same_toml, mtime, wt))

    for _sl, _st, _mt, wt in sorted(ranked, key=lambda x: (x[0], x[1], x[2]), reverse=True):
        label = "main" if wt == MAIN else wt.name
        src, dst = wt / target_rel, dest / target_rel
        locks = sorted({e for d in (src, *profile_dirs(src)) if d.is_dir()
                        for e in d.iterdir() if e.name.startswith(".cargo") and "lock" in e.name and e.is_file()})
        with contextlib.ExitStack() as stack:
            try:
                for lf in locks:
                    fd = os.open(lf, os.O_RDONLY)
                    stack.callback(os.close, fd)
                    fcntl.flock(fd, fcntl.LOCK_SH | fcntl.LOCK_NB)
            except BlockingIOError:
                print(f"worktree: skipped {label}/{target_rel} (build in progress)", file=sys.stderr)
                continue
            dst.mkdir(parents=True, exist_ok=True)
            for meta in (".rustc_info.json", "CACHEDIR.TAG"):
                if (src / meta).is_file():
                    reflink_copy(src / meta, dst / meta)
            for prof in profile_dirs(src):
                prof_dst = dst / prof.relative_to(src)
                prof_dst.mkdir(parents=True, exist_ok=True)
                for sub in ("deps", ".fingerprint", "build"):
                    if (prof / sub).is_dir():
                        reflink_copy(prof / sub, prof_dst / sub)
                prune_own(prof_dst)
            return label
    return None


def seed_node_modules(trees: list[Path], dest: Path, preferred: str | None) -> str | None:
    dest_lock = dest / "desktop/ui/package-lock.json"
    if not dest_lock.is_file():
        return None
    matches = [
        (int(("main" if wt == MAIN else wt.name) == preferred), wt) for wt in trees
        if (wt / "desktop/ui/node_modules/.package-lock.json").is_file()
        and (wt / "desktop/ui/package-lock.json").is_file()
        and filecmp.cmp(wt / "desktop/ui/package-lock.json", dest_lock, shallow=False)
    ]
    if not matches:
        return None
    wt = max(matches, key=lambda x: x[0])[1]
    dst_nm = dest / "desktop/ui/node_modules"
    reflink_copy(wt / "desktop/ui/node_modules", dst_nm)
    ts = max(time.time(), dest_lock.stat().st_mtime + 1.0)
    os.utime(dst_nm / ".package-lock.json", (ts, ts))
    return "main" if wt == MAIN else wt.name


def cmd_worktree_create(name: str, base: str) -> None:
    dest = wt_path(name)
    if dest.exists():
        raise SystemExit(f"worktree: {dest} already exists")
    if git(MAIN, "remote", "get-url", "origin", check=False).returncode == 0:
        git(MAIN, "fetch", "--quiet", "origin", *(["main"] if base == "origin/main" else []))
    dest.parent.mkdir(parents=True, exist_ok=True)
    git(MAIN, "worktree", "add", "--quiet", "-b", name, str(dest), base)

    if not can_reflink(dest):
        print(f"{dest} · cold (no reflinks)")
        return
    trees = [wt for wt in list_worktrees() if wt != dest.resolve() and wt.is_dir()]
    t_src = seed_cargo(trees, dest, "Cargo.lock", "target")
    d_src = seed_cargo(trees, dest, "desktop/app/Cargo.lock", "desktop/app/target")
    n_src = seed_node_modules(trees, dest, d_src or t_src)
    seeded = [(k, s) for k, s in (("target", t_src), ("desktop/app/target", d_src), ("node_modules", n_src)) if s]
    if not seeded:
        summary = "cold (no warm source)"
    elif len({s for _, s in seeded}) == 1:
        summary = f"seeded {', '.join(k for k, _ in seeded)} from {seeded[0][1]} (reflink)"
    else:
        summary = f"seeded {', '.join(f'{k} ({s})' for k, s in seeded)} (reflink)"
    print(f"{dest} · {summary}")


# --- worktree removal -----------------------------------------------------------------------

def commits_safe(wt: Path, branch: str) -> bool:
    head = git(wt, "rev-parse", "HEAD").stdout.strip()
    if git(wt, "merge-base", "--is-ancestor", head, "origin/main", check=False).returncode == 0:
        return True
    # A squash merge leaves other commits on main. When a merge of the branch would change nothing
    # there, all of its work is in main already.
    merged = git(wt, "merge-tree", "--write-tree", "origin/main", head, check=False)
    if merged.returncode == 0 and merged.stdout.strip() == git(wt, "rev-parse", "origin/main^{tree}").stdout.strip():
        return True
    ref = f"refs/remotes/origin/{branch}" if branch and git(
        wt, "rev-parse", "--verify", "--quiet", f"refs/remotes/origin/{branch}", check=False
    ).returncode == 0 else ""
    if not ref:
        up = git(wt, "rev-parse", "--abbrev-ref", "@{u}", check=False).stdout.strip()
        ref = up if up and up != "origin/main" else ""
    if not ref or git(wt, "merge-base", "--is-ancestor", head, ref, check=False).returncode != 0:
        return False
    if branch and git(MAIN, "remote", "get-url", "origin", check=False).returncode == 0:
        ls = git(MAIN, "ls-remote", "--heads", "origin", branch, check=False)
        if ls.returncode == 0:
            return bool(ls.stdout.strip())
    return True


def cmd_worktree_rm(name: str, force: bool) -> None:
    wt = wt_path(name).resolve()
    if not wt.is_dir() or wt not in list_worktrees():
        raise SystemExit(f"worktree-rm: no registered worktree at {wt}")
    cwd = Path.cwd().resolve()
    if cwd == wt or wt in cwd.parents:
        raise SystemExit(f"worktree-rm: cannot remove the worktree you are standing in ({wt})")

    branch = git(wt, "symbolic-ref", "--quiet", "--short", "HEAD", check=False).stdout.strip()
    if not force:
        if dirty := git(wt, "status", "--porcelain").stdout.strip():
            raise SystemExit(f"worktree-rm: refusing to remove '{name}': uncommitted changes:\n{dirty}\n"
                             f"Pass 'force' to remove anyway: just worktree-rm {name} force")
        git(MAIN, "fetch", "--quiet", "origin", check=False)
        if not commits_safe(wt, branch):
            log = git(wt, "log", "--oneline", "origin/main..HEAD", check=False).stdout.strip()
            raise SystemExit(
                f"worktree-rm: refusing to remove '{name}': work is neither on a live remote branch "
                f"nor in origin/main:\n{log}\n"
                f"Pass 'force' to lose them: just worktree-rm {name} force"
            )

    rig_py = wt / "tools/rig/rig.py"
    for rig_json in sorted((wt / ".rig/homes").glob("*/rig.json")):
        rname = rig_json.parent.name
        done = subprocess.run([sys.executable, "-B", str(rig_py), "down", rname],
                              capture_output=True, text=True, stdin=subprocess.DEVNULL)
        if done.returncode:
            raise SystemExit(f"worktree-rm: failed to stop rig '{rname}':\n{(done.stderr or done.stdout).strip()}")
        if left := json.loads(done.stdout).get("left"):
            raise SystemExit(f"worktree-rm: rig '{rname}' left processes running: {left}")

    if (wt / ".emulator").is_file():
        cmd_emulator_stop(wt)

    git(MAIN, "worktree", "remove", "--force", str(wt))
    if branch and branch != "main":
        git(MAIN, "branch", "-D", branch)
    print(f"removed worktree {name}" + (f" (branch {branch})" if branch else ""))


# --- per-worktree emulator ------------------------------------------------------------------

def sdk_bin(rel: str) -> Path:
    return Path(os.environ.get("ANDROID_HOME", Path.home() / "Android/Sdk")) / rel

def adb_devices(adb: Path) -> dict[str, str]:
    out = subprocess.run([str(adb), "devices"], capture_output=True, text=True, check=True).stdout
    return {p[0]: p[1] for line in out.splitlines()[1:] if len(p := line.split()) >= 2}

def port_busy(port: int) -> bool:
    for family, host in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
        with contextlib.suppress(OSError), socket.socket(family, socket.SOCK_STREAM) as s:
            s.settimeout(0.2)
            if s.connect_ex((host, port)) == 0:
                return True
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            s.bind(("127.0.0.1", port))
        return False
    except OSError:
        return True

def load_emulator(root: Path) -> dict | None:
    if not (path := root / ".emulator").is_file():
        return None
    data = json.loads(path.read_text())
    if not (isinstance(data, dict) and {"serial", "port", "pid", "start_ticks"} <= data.keys()):
        raise SystemExit(f"emulator: corrupt record in {path}")
    return data


def cmd_emulator_serial(root: Path) -> None:
    rec = load_emulator(root)
    if not rec or not rig.is_ours(rec) or adb_devices(sdk_bin("platform-tools/adb")).get(rec["serial"]) != "device":
        msg = f"recorded emulator {rec['serial']} (pid {rec['pid']}) is not running" if rec else "no emulator recorded for this worktree"
        raise SystemExit(f"{msg}; run 'just android-emulator' first")
    print(rec["serial"])


def cmd_emulator_stop(root: Path) -> None:
    path, rec = root / ".emulator", load_emulator(root)
    if not rec:
        print("no emulator recorded for this worktree")
        return
    if not rig.is_ours(rec):
        path.unlink(missing_ok=True)
        print(f"{rec['serial']} (pid {rec['pid']}) is no longer running; removed stale record")
        return
    adb = sdk_bin("platform-tools/adb")
    subprocess.run([str(adb), "-s", rec["serial"], "emu", "kill"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if rig.wait_gone([rec["pid"]], 15):
        rig.signal_pid(rec["pid"], signal.SIGTERM)
        if rig.wait_gone([rec["pid"]], 5):
            rig.signal_pid(rec["pid"], signal.SIGKILL)
            rig.wait_gone([rec["pid"]], 3)
    if rig.is_ours(rec):
        raise SystemExit(f"emulator: failed to stop {rec['serial']} (pid {rec['pid']} still running)")
    deadline = time.monotonic() + 5.0
    while time.monotonic() < deadline and rec["serial"] in adb_devices(adb):
        time.sleep(0.2)
    path.unlink(missing_ok=True)
    print(f"stopped {rec['serial']}")


def cmd_emulator_up(avd: str) -> None:
    adb, emu = sdk_bin("platform-tools/adb"), sdk_bin("emulator/emulator")
    subprocess.run([str(adb), "start-server"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
    wt_slug = re.sub(r"[^A-Za-z0-9_.-]", "-", REPO.name)

    with rig.locked("emulator", rig.SHARED_RIG):
        rec, serials = load_emulator(REPO), adb_devices(adb)
        if rec and rig.is_ours(rec):
            already, log = True, None
        else:
            already = False
            port = next((p for p in range(5554, 5682, 2)
                         if p not in SKIP_EMU_PORTS and f"emulator-{p}" not in serials
                         and not port_busy(p) and not port_busy(p + 1)), None)
            if port is None:
                raise SystemExit("emulator: no free even port in 5554..5680")
            serial, log = f"emulator-{port}", Path(tempfile.gettempdir()) / f"ortzi-emulator-{wt_slug}-{port}.log"
            with open(log, "wb") as out:
                proc = subprocess.Popen(
                    [str(emu), "-avd", avd, "-port", str(port), "-read-only",
                     "-no-window", "-no-audio", "-no-boot-anim", "-gpu", "swiftshader_indirect"],
                    stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, start_new_session=True,
                )
            ticks = rig.start_ticks(proc.pid)
            if ticks is None:
                raise SystemExit(f"emulator exited at once; see {log}")
            rec = {"serial": serial, "port": port, "pid": proc.pid, "start_ticks": ticks}
            tmp = REPO / ".emulator.tmp"
            tmp.write_text(json.dumps(rec) + "\n")
            tmp.replace(REPO / ".emulator")

            deadline = time.monotonic() + 20.0
            while time.monotonic() < deadline:
                if not rig.is_ours(rec):
                    (REPO / ".emulator").unlink(missing_ok=True)
                    raise SystemExit(f"emulator exited early; see {log}")
                if port_busy(port) or serial in adb_devices(adb):
                    break
                time.sleep(0.2)
            else:
                raise SystemExit(f"emulator {serial} did not bind port {port} within 20s; see {log}")

    while subprocess.run([str(adb), "-s", rec["serial"], "shell", "getprop", "sys.boot_completed"],
                         capture_output=True, text=True).stdout.strip() != "1":
        if not rig.is_ours(rec):
            (REPO / ".emulator").unlink(missing_ok=True)
            raise SystemExit(f"{rec['serial']} stopped before boot completed" + (f"; see {log}" if log else ""))
        time.sleep(1)
    print(f"{rec['serial']} is already up" if already else f"{rec['serial']} is up (log: {log})")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("worktree-create"); c.add_argument("name"); c.add_argument("base", nargs="?", default="origin/main")
    r = sub.add_parser("worktree-rm"); r.add_argument("name"); r.add_argument("force", nargs="?", default="")
    sub.add_parser("emulator-up").add_argument("avd", nargs="?", default="ortzi_pixel")
    sub.add_parser("emulator-stop")
    sub.add_parser("emulator-serial")
    sub.add_parser("free-port").add_argument("skip", nargs="*", type=int)
    a = p.parse_args()
    if a.cmd == "worktree-rm" and a.force not in ("", "force"):
        raise SystemExit(f"worktree-rm: second argument must be 'force' (got {a.force!r})")
    {"worktree-create": lambda: cmd_worktree_create(a.name, a.base),
     "worktree-rm": lambda: cmd_worktree_rm(a.name, a.force == "force"),
     "emulator-up": lambda: cmd_emulator_up(a.avd),
     "emulator-stop": lambda: cmd_emulator_stop(REPO),
     "emulator-serial": lambda: cmd_emulator_serial(REPO),
     "free-port": lambda: print(rig.free_port(set(a.skip)))}[a.cmd]()


if __name__ == "__main__":
    main()
