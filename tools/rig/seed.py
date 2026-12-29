#!/usr/bin/env python3
"""Seed a starting rig over the gateway's own API. Run by ``rig.py up`` with the rig's Python.

Two bots, each with its bot chat. ``alpha`` has two projects with sessions, one project with
none, and one session without a project.
"""

import json
import os
import sys
import time
import uuid
from pathlib import Path

from client import CLIENT, ConnectionClosed, Gateway, RpcError, Timeout

BOT_CHAT = "Bot Chat"
PROJECTS = {"Atlas": ["Plan the atlas index", "Fix the atlas export"], "Borealis": ["Tune the borealis search"],
            "Cassini": []}
LOOSE_SESSION = "A question without a project"


def wait_ready(rig, timeout=180):
    """The web server listens before the gateway behind it serves every profile."""
    deadline = time.monotonic() + timeout
    while True:
        gateway = None
        try:
            gateway = Gateway(rig)
            names = {p["name"] for p in gateway.call("profiles.list", timeout=15)["profiles"]}
            if {"alpha", "beta"} <= names:
                gateway.call("session.active_list", {"profile": "beta"}, timeout=15)
                return gateway
        except (OSError, ConnectionClosed, RpcError, Timeout) as exc:
            # Until the gateway is up the server closes the socket with 4513 gateway_starting.
            if time.monotonic() > deadline:
                raise SystemExit(f"seed: the gateway did not become ready: {exc}") from exc
        if gateway:
            gateway.close()
        time.sleep(1)


def session(gateway, profile, title, **params):
    """A titled session with one finished turn, so it is stored like a used one."""
    created = gateway.call("session.create", {"profile": profile, "source": "gui", "client": CLIENT,
                                              "title": title, **params})
    sid = created["session_id"]
    gateway.call("prompt.submit", {"profile": profile, "session_id": sid, "submission_id": uuid.uuid4().hex,
                                   "text": f"{title}. [[say Noted: {title}]]"})
    _, done = gateway.event("message.complete", session=sid)
    if done["payload"].get("status") != "complete":
        raise SystemExit(f"seed: the turn of {title!r} ended {done['payload']}")
    return created["stored_session_id"]


def main():
    rig = json.loads((Path(__file__).resolve().parents[2] / ".rig" / "homes" / sys.argv[1] / "rig.json")
                     .read_text())
    gateway = wait_ready(rig)
    gateway.call("client.hello", {"capabilities": {"server_requests": True}})
    for bot in ("alpha", "beta"):
        session(gateway, bot, BOT_CHAT, hidden=True, follow_profile_config=True)
    for name, titles in PROJECTS.items():
        folder = Path(rig["workspace"]) / name.lower()
        folder.mkdir(exist_ok=True)
        gateway.call("projects.create", {"profile": "alpha", "name": name, "folders": [str(folder)],
                                         "primary_path": str(folder)})
        for title in titles:
            session(gateway, "alpha", title, cwd=str(folder), cwd_explicit=True)
    # Hermes groups any other folder into a project of its own; only a home folder counts as none.
    session(gateway, "alpha", LOOSE_SESSION, cwd=os.environ["HOME"], cwd_explicit=True)
    gateway.close()


if __name__ == "__main__":
    main()
