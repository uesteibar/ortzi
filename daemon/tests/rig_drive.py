#!/usr/bin/env python3
"""Drives a rig for the daemon's rig test, one step per line on stdin, one JSON line per step.

    rig_drive.py <ortzi checkout> <rig name>

Steps: ``bearer`` (an app's token for the daemon's API), ``open-approval``, ``answer-approval``,
``open-question``, ``answer-question``, ``chat-reply``, ``quit``. An open step returns when the
gateway has asked; an answer or a reply returns when the turn has ended. Re-runs itself with the
rig's own Python.
"""
from __future__ import annotations

import json
import os
import sys
import uuid
from pathlib import Path

REPO = Path(sys.argv[1]).resolve()
RIG = json.loads((REPO / ".rig" / "homes" / sys.argv[2] / "rig.json").read_text())
if sys.executable != RIG["python"]:
    os.execve(RIG["python"], [RIG["python"], "-B", __file__, *sys.argv[1:]],
              {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"})
sys.path.insert(0, str(REPO / "tools" / "rig"))
import smoke  # noqa: E402
from client import CLIENT, Gateway, sign_in  # noqa: E402

smoke.CLIENT, smoke.Gateway = CLIENT, Gateway


def say(value):
    print(json.dumps(value), flush=True)


run = smoke.Run(RIG)
gateway = run.connect()
open_steps = {}
try:
    for line in sys.stdin:
        step = line.strip()
        if step == "quit":
            break
        if step == "bearer":
            say({"bearer": sign_in(RIG)})
        elif step in ("open-approval", "open-question"):
            kind = "approval" if step == "open-approval" else "clarify"
            mark = uuid.uuid4().hex[:8]
            text = (f"Clean. [[run {mark} | About to clean.]] [[say Finished.]]" if kind == "approval"
                    else "Choose. [[ask Which colour? | red | blue]] [[say Thanks.]]")
            sid = smoke.new_session(gateway)
            index, request = smoke.ask(gateway, sid, text, kind)
            payload = request["payload"]
            open_steps[kind] = (sid, index, request["execution_generation"],
                                payload.get("prompt_id") or payload.get("request_id"))
            say({"session": sid, "prompt_id": open_steps[kind][3]})
        elif step in ("answer-approval", "answer-question"):
            kind = "approval" if step == "answer-approval" else "clarify"
            sid, index, generation, prompt_id = open_steps.pop(kind)
            if kind == "approval":
                smoke.call(gateway, "approval.respond", sid, execution_generation=generation,
                           prompt_id=prompt_id, choice="once")
            else:
                smoke.call(gateway, "clarify.respond", sid, execution_generation=generation,
                           prompt_id=prompt_id, answer="blue")
            smoke.complete(gateway, sid, index)
            say({"session": sid, "ended": True})
        elif step == "chat-reply":
            chat = next(p for p in gateway.call("profiles.list", {})["profiles"]
                        if p["name"] == smoke.PROFILE)["canonical_session"]
            chat_id = chat if isinstance(chat, str) else chat.get("session_id") or chat["id"]
            smoke.call(gateway, "session.resume", chat_id)
            index, _ = smoke.start_turn(gateway, chat_id, "Hello. [[say Hello from the bot chat.]]")
            smoke.complete(gateway, chat_id, index)
            say({"session": chat_id, "ended": True})
        else:
            say({"error": f"unknown step {step}"})
finally:
    run.close()
