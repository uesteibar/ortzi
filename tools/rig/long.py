#!/usr/bin/env python3
"""Give a running rig a long conversation, written by the gateway itself: many turns, each with a tool
call whose output is some kilobytes. Run by ``rig.py long`` with the rig's Python.

It goes into ``alpha``'s bot chat, or with a title into a new session of ``alpha``. Prints its id.
"""

import json
import sys
import time
import uuid
from pathlib import Path

from client import CLIENT, Gateway

PROFILE = "alpha"
OUTPUT_KB = 4
# Every so often a turn runs two tools, as real work does.
DOUBLE_EVERY = 5
REPLY = ("Done with step {step}. The index was checked against the export, the counts agree and "
         "nothing else changed. See `notes/step-{step}.md` for the details.")


def prompt(step):
    tools = 2 if step % DOUBLE_EVERY == 0 else 1
    calls = " ".join(f"[[print {OUTPUT_KB} | Looking at part {part} of step {step}.]]"
                     for part in range(1, tools + 1))
    return f"Step {step}: check the next part of the export. {calls} [[say {REPLY.format(step=step)}]]"


def open_session(gateway, title):
    """(id on the wire, stored id) of the bot chat, or of a new session with *title*."""
    if not title:
        profiles = gateway.call("profiles.list")["profiles"]
        stored = next(p for p in profiles if p["name"] == PROFILE)["canonical_session"]["id"]
        resumed = gateway.call("session.resume", {"profile": PROFILE, "session_id": stored,
                                                  "omit_messages": True})
        return resumed["session_id"], stored
    created = gateway.call("session.create", {"profile": PROFILE, "source": "gui", "client": CLIENT,
                                              "title": title})
    return created["session_id"], created["stored_session_id"]


def main():
    name, turns = sys.argv[1], int(sys.argv[2])
    title = sys.argv[3] if len(sys.argv) > 3 else ""
    rig = json.loads((Path(__file__).resolve().parents[2] / ".rig" / "homes" / name / "rig.json")
                     .read_text())
    gateway = Gateway(rig)
    gateway.call("client.hello", {"capabilities": {"server_requests": True}})
    sid, stored = open_session(gateway, title)
    started = time.monotonic()
    for step in range(1, turns + 1):
        seen = len(gateway.events)
        gateway.call("prompt.submit", {"profile": PROFILE, "session_id": sid,
                                       "submission_id": uuid.uuid4().hex, "text": prompt(step)})
        _, done = gateway.event("message.complete", session=sid, after=seen, timeout=120)
        if done["payload"].get("status") != "complete":
            raise SystemExit(f"long: step {step} ended {done['payload']}")
        if step % 20 == 0:
            print(f"long: {step}/{turns} turns, {time.monotonic() - started:.0f}s", file=sys.stderr, flush=True)
    gateway.close()
    print(json.dumps({"id": stored, "turns": turns}))


if __name__ == "__main__":
    main()
