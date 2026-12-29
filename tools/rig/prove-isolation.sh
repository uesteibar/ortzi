#!/usr/bin/env bash
# Show that two rigs share nothing with each other or with the live install.
#
#   prove-isolation.sh        starts rigs `a` and `b`, checks them, stops them
#
# Exits non-zero on the first thing that does not hold. It only reads /proc of rig processes;
# the live install appears here as a path prefix that nothing may point into.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
live="$HOME/.hermes"
py=/usr/bin/python3

fail() { echo "FAIL: $*" >&2; exit 1; }
short() { local path=${1//"$repo"/<repo>}; echo "${path//"$HOME"/\~}"; }

field() { # field <rig> <key>: a value of rig.json; lists come out space separated
    "$py" -c 'import json,sys; v=json.load(open(sys.argv[1]))[sys.argv[2]]; print(*(v if isinstance(v,list) else [v]))' \
        "$repo/.rig/homes/$1/rig.json" "$2"
}

tagged() { # pids of every process carrying this rig's tag
    local dir
    for dir in /proc/[0-9]*; do
        if grep -qzxF "ORTZI_RIG_TAG=$1" "$dir/environ" 2>/dev/null; then echo "${dir#/proc/}"; fi
    done
}

descendants() { # every child, grandchild, ... of a pid
    local child
    for child in $(cat /proc/"$1"/task/*/children 2>/dev/null || true); do
        echo "$child"
        descendants "$child"
    done
}

cleanup() {
    for name in a b; do "$py" "$here/rig.py" down "$name" >/dev/null 2>&1 || true; done
}
trap cleanup EXIT

echo "== start a and b together"
"$py" "$here/rig.py" up a >/dev/null &
first=$!
"$py" "$here/rig.py" up b >/dev/null &
second=$!
wait "$first" || fail "rig a did not start"
wait "$second" || fail "rig b did not start"
"$py" "$here/rig.py" status | grep -P '^[ab]\t' | while IFS= read -r line; do short "$line"; done

echo "== different ports and homes"
for name in a b; do echo "$name ports=$(field $name ports) home=$(short "$(field $name home)")"; done
[[ $(field a home) != "$(field b home)" ]] || fail "same home"
for port in $(field a ports); do
    [[ " $(field b ports) " != *" $port "* ]] || fail "port $port is shared"
done

echo "== a session made on a does not exist on b"
env -i PATH=/usr/bin:/bin "$(field a python)" -B - "$repo" <<'PY'
import json, sys, urllib.error, urllib.request, uuid
from pathlib import Path

repo = Path(sys.argv[1])
sys.path.insert(0, str(repo / "tools" / "rig"))
from client import CLIENT, Gateway, RpcError

rigs = {n: json.loads((repo / ".rig" / "homes" / n / "rig.json").read_text()) for n in "ab"}
gateways = {n: Gateway(rigs[n]) for n in "ab"}
for gateway in gateways.values():
    gateway.call("client.hello", {"capabilities": {"server_requests": True}})

def titles(name):
    reply = gateways[name].call("session.list", {"profile": "alpha", "limit": 200, "include_hidden": True})
    return [s.get("title") for s in reply["sessions"]]

mark = f"only on a {uuid.uuid4().hex[:8]}"
a, b = gateways["a"], gateways["b"]
sid = a.call("session.create", {"profile": "alpha", "source": "gui", "client": CLIENT, "title": mark})["session_id"]
# A long tool call, so that a tool process exists while the processes are inspected below.
a.call("prompt.submit", {"profile": "alpha", "session_id": sid, "submission_id": uuid.uuid4().hex,
                         "text": "[[tool 45 | Working.]]"})
a.event("tool.start", sid)
assert mark in titles("a"), "a does not list its own session"
assert mark not in titles("b"), "b lists a's session"
print(f"a lists '{mark}'; b does not ({len(titles('b'))} sessions)")
try:
    b.call("session.resume", {"profile": "alpha", "session_id": sid})
    raise SystemExit("FAIL: b resumed a's session id")
except RpcError as exc:
    print(f"b refuses a's session id: {str(exc)[:120]}")
request = urllib.request.Request(rigs["b"]["http_url"] + "/api/profiles/sessions",
                                 headers={"Authorization": f"Bearer {rigs['a']['token']}"})
try:
    urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=10)
    raise SystemExit("FAIL: b accepted a's token")
except urllib.error.HTTPError as exc:
    print(f"b answers a's token with HTTP {exc.code}")
PY

echo "== every rig process lives under .rig/ and touches nothing under ~/.hermes"
all=()
for name in a b; do
    tag=$(field $name tag)
    roots=$("$py" -c 'import json,sys; print(*[r["pid"] for r in json.load(open(sys.argv[1]))["procs"]])' \
        "$repo/.rig/homes/$name/rig.json")
    pids=$( { tagged "$tag"; for pid in $roots; do echo "$pid"; descendants "$pid"; done; } | sort -un)
    for pid in $pids; do
        [[ -r /proc/$pid/environ ]] || continue
        home=$(tr '\0' '\n' </proc/"$pid"/environ | sed -n 's/^HERMES_HOME=//p')
        [[ $home == "$repo"/.rig/* ]] || fail "$name pid $pid: HERMES_HOME='$home'"
        if grep -qaF "$live" /proc/"$pid"/environ; then fail "$name pid $pid: its environment names ~/.hermes"; fi
        cwd=$(readlink /proc/"$pid"/cwd)
        exe=$(readlink /proc/"$pid"/exe)
        files=0
        for target in "$cwd" "$exe" $(for fd in /proc/"$pid"/fd/*; do readlink "$fd" || true; done) \
            $(awk '$6 ~ /^\// {print $6}' /proc/"$pid"/maps | sort -u); do
            [[ $target != "$live" && $target != "$live"/* ]] || fail "$name pid $pid points at $target"
            files=$((files + 1))
        done
        command=$(tr '\0' ' ' </proc/"$pid"/cmdline)
        echo "$name pid=$pid HERMES_HOME=$(short "$home") cwd=$(short "$cwd") checked=$files cmd=$(short "${command:0:70}")"
        all+=("$pid")
    done
done

echo "== stop both; no rig process left"
tags="$(field a tag) $(field b tag)"
ports="$(field a ports) $(field b ports)"
for name in a b; do "$py" "$here/rig.py" down "$name"; done
for tag in $tags; do
    left=$(tagged "$tag")
    [[ -z $left ]] || fail "still tagged: $left"
done
for pid in "${all[@]}"; do
    state=$(awk '{print $3}' /proc/"$pid"/stat 2>/dev/null || true)
    [[ -z $state || $state == Z ]] || fail "pid $pid still runs"
done
for port in $ports; do
    if (exec 3<>/dev/tcp/127.0.0.1/"$port") 2>/dev/null; then fail "port $port still listens"; fi
done
echo "${#all[@]} processes checked and gone; ports $ports closed"
echo "PASS isolation"
