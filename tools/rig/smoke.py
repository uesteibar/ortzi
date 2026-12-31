#!/usr/bin/env python3
"""Drive the main chat flows of a running rig over its real WebSocket: assert and record.

    smoke.py <rig> [letter ...]

Each scenario prints PASS, FAIL or SKIP with one line, and writes every frame of its sockets to
``fixtures/<gateway version>/<scenario>.jsonl``. Re-runs itself with the rig's own Python.
"""

from __future__ import annotations

import json
import os
import pwd
import socket
import sys
import time
import uuid
from pathlib import Path

sys.dont_write_bytecode = True
REPO = Path(__file__).resolve().parents[2]
PROFILE = "alpha"


class Skip(Exception):
    """This gateway cannot do the scenario."""


class Run:
    """One scenario's sockets and the frames they exchanged."""

    def __init__(self, rig):
        self.rig, self.record, self.viewers = rig, [], []

    def connect(self, viewer="a", declare=True):
        gateway = Gateway(self.rig, self.record, viewer)
        self.viewers.append(gateway)
        if declare:
            gateway.call("client.hello", {"capabilities": {"server_requests": True}})
            gateway.call("client.capabilities", {"server_requests": True, "client": CLIENT})
        return gateway

    def close(self):
        for gateway in self.viewers:
            gateway.close()


def call(gateway, method, sid=None, **params):
    if sid:
        params["session_id"] = sid
    return gateway.call(method, {"profile": PROFILE, **params})


def new_session(gateway):
    return call(gateway, "session.create", source="gui", client=CLIENT)["session_id"]


def submit(gateway, sid, text, **extra):
    return call(gateway, "prompt.submit", sid, text=text, submission_id=uuid.uuid4().hex, **extra)


def start_turn(gateway, sid, text):
    """Submit and wait until the turn runs: (event index of its start, execution generation)."""
    after = len(gateway.events)
    submit(gateway, sid, text)
    index, started = gateway.event("message.start", sid, after)
    return index, started["execution_generation"]


def complete(gateway, sid, after=0, timeout=60):
    return gateway.event("message.complete", sid, after, timeout)


def rows(gateway, sid):
    return call(gateway, "session.transcript", sid, order="oldest", limit=200)["rows"]


def brief(row):
    """``role`` or ``role/display_kind`` of a transcript row."""
    return row["role"] + (f"/{row['display_kind']}" if row.get("display_kind") else "")


def pending_texts(gateway, sid, after=0):
    """Wait for a ``session.info`` that lists a pending prompt: its texts."""
    _, info = gateway.event("session.info", sid, after, where=lambda p: any(
        x["status"] == "queued" for x in p.get("pending") or []))
    return [x.get("text") for x in info["payload"]["pending"] if x["status"] == "queued"]


def active(gateway):
    return {row["id"]: row for row in call(gateway, "session.active_list")["sessions"]}


# --- scenarios ------------------------------------------------------------------------------

def sign_in(run):
    gateway = run.connect()
    described = gateway.call("runtime.describe", {})
    bots = {p["name"]: p for p in gateway.call("profiles.list", {})["profiles"]}
    assert {"alpha", "beta"} <= set(bots), f"bots: {sorted(bots)}"
    for name in ("alpha", "beta"):
        chat = bots[name].get("canonical_session")
        assert chat, f"{name} has no bot chat"
    listed = call(gateway, "session.list", limit=100, include_hidden=True)["sessions"]
    stored = call(gateway, "session.list", scope="stored", limit=100)["sessions"]
    # The REST twins an app may use; recorded beside the frames.
    rest = {}
    for path in ("/api/profiles/sessions?profile=all&limit=50", "/api/profiles/projects/tree"):
        rest[path] = gateway.rest(path)
        run.record.append({"viewer": "a", "dir": "rest", "path": path, "response": rest[path]})
    # Hidden sessions (the bot chats) are left out of the REST list, and beta has nothing else.
    across = rest["/api/profiles/sessions?profile=all&limit=50"]["sessions"]
    assert any(row["title"] == "Plan the atlas index" and row["profile"] == "alpha" for row in across), \
        "the REST list lacks a seeded session"
    assert not any(row["title"] == "Bot Chat" for row in across), "the REST list carries a hidden bot chat"
    titles = [s.get("title") for s in listed]
    assert "Bot Chat" in titles and "Plan the atlas index" in titles, f"sessions: {titles}"
    tree = call(gateway, "projects.tree")["projects"]
    # Hermes adds a project of its own ("isAuto") for sessions made later in any other folder.
    named = {p["label"]: p for p in tree if not p["isNoProject"] and not p["isAuto"]}
    assert set(named) == {"Atlas", "Borealis", "Cassini"}, f"projects: {sorted(named)}"
    inside = {label: sorted(s["title"] for s in p["previewSessions"]) for label, p in named.items()}
    assert inside == {"Atlas": ["Fix the atlas export", "Plan the atlas index"],
                      "Borealis": ["Tune the borealis search"], "Cassini": []}, inside
    loose = [s["title"] for p in tree if p["isNoProject"] for s in p["previewSessions"]]
    assert "A question without a project" in loose, f"outside any project: {loose}"
    assert gateway.requests == [], "the gateway sent a server request at sign-in"
    return (f"subprotocol={gateway.subprotocol!r}; {len(described['capabilities'])} capabilities; "
            f"bots {sorted(bots)}; {len(listed)} sessions of alpha ({len(stored)} with scope=stored, row keys "
            f"{sorted(stored[0]) if stored else []}); projects {sorted(named)}, plus auto "
            f"{sorted(p['label'] for p in tree if p['isAuto'])}")


def plain_turn(run):
    gateway = run.connect()
    sid = new_session(gateway)
    index, _ = start_turn(gateway, sid, "Say something slowly. [[stream 6 0.3]]")
    _, done = complete(gateway, sid, index)
    payload = done["payload"]
    deltas = [e["payload"]["text"] for e in gateway.events[index:]
              if e["type"] == "message.delta" and e.get("session_id") == sid]
    assert len(deltas) >= 2, f"the reply was not streamed: {len(deltas)} delta(s)"
    assert "".join(deltas).strip() == payload["text"].strip(), "deltas do not add up to the final text"
    stored = rows(gateway, sid)
    assert [brief(r) for r in stored] == ["user", "assistant"], [brief(r) for r in stored]
    ids = [r["row_id"] for r in stored]
    persisted = payload.get("persisted_turn")
    assert persisted, f"message.complete carries no row ids; keys: {sorted(payload)}"
    return f"{len(deltas)} deltas; transcript row ids {ids}; persisted_turn {json.dumps(persisted)}"


def steer(run):
    gateway = run.connect()
    sid = new_session(gateway)
    # The reply after the tool streams slowly, to leave time to read the transcript mid-turn.
    index, generation = start_turn(gateway, sid, "Work. [[tool 4 | Running the tool first.]] [[stream 20 0.3]]")
    gateway.event("tool.start", sid, index)
    before = [brief(r) for r in rows(gateway, sid)]
    after = len(gateway.events)
    result = call(gateway, "session.steer", sid, execution_generation=generation, text="STEER also check the logs")
    assert result["status"] != "rejected", f"steer rejected: {result}"
    midturn = None
    deadline = time.monotonic() + 40
    while midturn is None and time.monotonic() < deadline:
        gateway.pump(0.5)
        current = [brief(r) for r in rows(gateway, sid)]
        # The turn is stored a moment before message.complete arrives, so the event cannot say
        # "mid-turn": a transcript that already holds the final reply is the end of the turn.
        if "user/steer" not in current:
            if any(e["type"] == "message.complete" and e.get("session_id") == sid for e in gateway.events[after:]):
                break
        elif "assistant" in current[current.index("user/steer"):]:
            break
        else:
            midturn = current
    _, done = complete(gateway, sid, index)
    stored = rows(gateway, sid)
    order = [brief(r) for r in stored]
    at = order.index("user/steer") if "user/steer" in order else None
    assert at is not None, f"no steer row: {order}"
    assert "assistant" in order[:at] and "assistant" in order[at + 1:], f"steer not between two parts: {order}"
    carried = sorted({e["type"] for e in gateway.events[after:] if "STEER" in json.dumps(e)})
    persisted = done["payload"].get("persisted_turn") or {}
    return (f"steer -> {result['status']}; rows {order}; rows while the tool ran {before}; steer row "
            f"{'readable during the turn: ' + str(midturn) if midturn else 'readable only after the turn'}; "
            f"persisted_turn.user_row_ids {persisted.get('user_row_ids')}; "
            f"events naming the steer: {carried or 'none'}")


def redirect(run):
    gateway = run.connect()
    sid = new_session(gateway)
    index, generation = start_turn(gateway, sid, "Talk. [[stream 40 0.2]]")
    gateway.wait(lambda: True if sum(e["type"] == "message.delta" for e in gateway.events[index:]) >= 4 else None,
                 20, "four deltas")
    started = time.monotonic()
    # The scripted model takes the text of a steer that ends a reply for its next prompt.
    first = call(gateway, "session.redirect", sid, execution_generation=generation,
                 text="REDIRECT the reply. [[tool 30 | Now a tool.]] [[say The end.]]")
    gateway.event("tool.start", sid, index)
    second = call(gateway, "session.redirect", sid, execution_generation=generation, text="REDIRECT the command.")
    assert [first["status"], second["status"]] == ["redirected"] * 2, f"answers: {first}, {second}"
    result = tool_result(gateway, sid, index)
    complete(gateway, sid, index)
    took = time.monotonic() - started
    assert took < 20, f"the turn waited {took:.0f}s for the command"
    assert "yielded_to_background" in json.dumps(result), f"the command: {result}"
    order = [brief(r) for r in rows(gateway, sid)]
    assert order == ["user", "assistant", "user", "assistant", "tool", "user/steer", "assistant"], order
    return f"a reply ended and a command of 30s went to the background, over after {took:.1f}s; rows {order}"


def queue(run):
    gateway = run.connect()
    sid = new_session(gateway)
    index, _ = start_turn(gateway, sid, "First. [[tool 4 | Working.]] [[say First done.]]")
    admitted = submit(gateway, sid, "Second. [[say Second done.]]", queued=True)
    assert admitted["status"] == "queued", admitted
    pending = pending_texts(gateway, sid, index)
    assert any("Second." in (t or "") for t in pending), f"pending: {pending}"
    first, _ = complete(gateway, sid, index)
    _, second = complete(gateway, sid, first + 1)
    assert second["payload"]["text"] == "Second done.", second["payload"]["text"]
    said = [r.get("text") for r in rows(gateway, sid) if r["role"] == "user"]
    assert [t.split(".")[0] for t in said] == ["First", "Second"], said
    return f"second shown pending ({admitted['status']}, seq {admitted['sequence']}), ran after the first"


def held_queue(run):
    gateway = run.connect()
    sid = new_session(gateway)
    index, generation = start_turn(gateway, sid, "First. [[tool 30 | Working for a long time.]]")
    gateway.event("tool.start", sid, index)
    submit(gateway, sid, "Second. [[say Second done.]]", queued=True)
    pending_texts(gateway, sid, index)
    stopping = len(gateway.events)
    call(gateway, "session.interrupt", sid, execution_generation=generation, hold_queue=True)
    first, done = complete(gateway, sid, stopping)
    gateway.event("session.info", sid, stopping, where=lambda p: p.get("queue_held") and not p.get("running"))
    gateway.pump(3)
    early = [e for e in gateway.events[first + 1:] if e["type"] == "message.start" and e.get("session_id") == sid]
    assert not early, "the held prompt started before resume"
    call(gateway, "prompt.resume_queue", sid)
    _, second = complete(gateway, sid, first + 1)
    assert second["payload"]["text"] == "Second done.", second["payload"]["text"]
    return (f"stop ended turn one as {done['payload'].get('outcome')}/{done['payload'].get('status')}; "
            f"queue held 3s, ran after prompt.resume_queue")


def ask(gateway, sid, text, kind):
    """Start a turn that asks: (index of the start, the request event)."""
    index, _ = start_turn(gateway, sid, text)
    _, request = gateway.event(f"{kind}.request", sid, index, timeout=30)
    return index, request


def tool_result(gateway, sid, after=0):
    """The result of the turn's tool, from the live event: transcript tool rows carry none."""
    _, done = gateway.event("tool.complete", sid, after)
    return done["payload"]["result"]


def approval(run):
    gateway = run.connect()
    outcomes = {}
    for choice in ("once", "deny"):
        sid = new_session(gateway)
        index, request = ask(gateway, sid, f"Clean. [[run {choice} | About to clean.]] [[say Finished {choice}.]]",
                             "approval")
        payload = request["payload"]
        waiting = active(gateway).get(sid, {}).get("status")
        reply = call(gateway, "approval.respond", sid, execution_generation=request["execution_generation"],
                     prompt_id=payload.get("prompt_id") or payload.get("request_id"), choice=choice)
        _, done = complete(gateway, sid, index)
        assert done["payload"]["text"] == f"Finished {choice}.", done["payload"]["text"]
        outcomes[choice] = (reply.get("status"), waiting, tool_result(gateway, sid, index))
    assert "was approved by the user" in outcomes["once"][2], f"allowed: {outcomes['once'][2][:200]}"
    assert "denied by user" in outcomes["deny"][2], f"denied: {outcomes['deny'][2][:200]}"
    assert gateway.requests == [], f"approval also arrived as a request: {gateway.requests}"
    # The same ask to a client that declares nothing: no client.hello, no client.capabilities.
    bare = run.connect("bare", declare=False)
    sid = new_session(bare)
    index, _ = start_turn(bare, sid, "Clean. [[run bare | About to clean.]] [[say Finished bare.]]")
    bare.pump(5)
    got = [e["type"] for e in bare.events[index:] if e["type"].startswith("approval")]
    without = f"got {got}" if got else "got no approval event"
    if any(t == "approval.request" for t in got):
        request = next(e for e in bare.events[index:] if e["type"] == "approval.request")
        call(bare, "approval.respond", sid, execution_generation=request["execution_generation"],
             prompt_id=request["payload"]["prompt_id"], choice="deny")
    complete(bare, sid, index)
    return (f"arrived as event approval.request (no server request); session status while waiting "
            f"{outcomes['once'][1]!r}; once -> {outcomes['once'][0]}, deny -> {outcomes['deny'][0]}; "
            f"client without capabilities {without}")


def question(run):
    gateway = run.connect()
    sid = new_session(gateway)
    index, request = ask(gateway, sid, "Choose. [[ask Which colour? | red | blue]] [[say Thanks.]]", "clarify")
    payload = request["payload"]
    assert "Which colour?" in json.dumps(payload) and "blue" in json.dumps(payload), payload
    reply = call(gateway, "clarify.respond", sid, execution_generation=request["execution_generation"],
                 prompt_id=payload.get("prompt_id") or payload.get("request_id"), answer="blue")
    _, done = complete(gateway, sid, index)
    assert done["payload"]["text"] == "Thanks.", done["payload"]["text"]
    result = tool_result(gateway, sid, index)
    assert "blue" in result, f"the answer is not in the tool result: {result[:200]}"
    assert gateway.requests == [], f"the question also arrived as a request: {gateway.requests}"
    return f"arrived as event clarify.request; answer -> {reply.get('status')}; payload keys {sorted(payload)}"


# Made up. The record holds `<value>` in its place.
VALUE = "made-up-7f3a"
LOGIN = json.dumps({"identifier": "someone@example.com", "password": VALUE})
# What the bot does, the request that this puts to him, his answer, and what the tool then says.
REQUESTS = [("[[key 3]]", "secret", {"value": VALUE}, '"success": true'),
            ("[[key 4]]", "secret", {"value": ""}, '"success": true'),
            ("[[sudo smoke]]", "sudo", {"value": VALUE}, "rig-sudo: a password came"),
            ("[[vault unlock]]", "vault.unlock_prompt", {"value": VALUE}, '"success": true'),
            ("[[page login]] [[vault save_login]]", "vault.save_login", {"value": LOGIN}, '"success": true'),
            ("[[page code]] [[vault enter_code]]", "vault.code", {"value": VALUE}, '"success": true')]


def requests(run):
    """What the gateway asks with a request of its own, which `session.resume` lists while it is open."""
    gateway = run.connect()
    gateway.answers_requests = True
    seen = []

    def asked(sid, method):
        request = gateway.wait(lambda: next(iter(gateway.requests), None), 40, f"{method} request")
        assert request["method"] == method, request
        gateway.requests.clear()
        opened = call(gateway, "session.resume", sid, omit_messages=True)["open_requests"]
        assert [r["id"] for r in opened] == [request["id"]], opened
        return request

    def said(sid, index, expected):
        _, done = complete(gateway, sid, index)
        assert expected in done["payload"]["text"], done["payload"]["text"][:300]

    for text, method, result, expected in REQUESTS:
        sid = new_session(gateway)
        index, _ = start_turn(gateway, sid, text)
        request = asked(sid, method)
        gateway.answer(request, result)
        said(sid, index, expected)
        seen.append(method)

    # A client that takes a whole set of questions gets them in one request, and locks each answer.
    sid = new_session(gateway)
    index = len(gateway.events)
    submit(gateway, sid, "[[ask First? | a | b || Second?]]", clarify_batch=True)
    request = asked(sid, "clarify")
    for question, answer in zip(request["params"]["questions"], ("b", "Words")):
        locked = call(gateway, "clarify.lock", request_id=request["id"], question_id=question["qid"], answer=answer)
    assert locked == {"status": "ok", "remaining": []}, locked
    said(sid, index, "Words")

    # More than one choice, and a guarded file.
    sid = new_session(gateway)
    index, request = ask(gateway, sid, "[[pick Which ones? | Android | macOS | Linux]]", "clarify")
    assert request["payload"]["multi_select"], request
    call(gateway, "clarify.respond", sid, execution_generation=request["execution_generation"],
         prompt_id=request["payload"]["prompt_id"], answer=json.dumps(["macOS", "Linux"]))
    said(sid, index, "Linux")
    sid = new_session(gateway)
    index, request = ask(gateway, sid, "[[write AGENTS.md | A rule.]]", "approval")
    call(gateway, "approval.respond", sid, execution_generation=request["execution_generation"],
         prompt_id=request["payload"]["prompt_id"], choice="deny")
    said(sid, index, "denied by the user")
    assert request["payload"]["choices"] == ["once", "deny"], request
    return f"{', '.join(seen)} and clarify arrived as requests, open in session.resume until answered"


def two_viewers(run):
    first = run.connect("a")
    sid = new_session(first)
    index, _ = start_turn(first, sid, "Hello. [[say Hi.]]")
    complete(first, sid, index)
    second = run.connect("b")
    call(second, "session.resume", sid)
    index, generation = start_turn(first, sid, "Work. [[tool 6 | Running.]] [[say Done.]]")
    second.event("message.start", sid)
    first.event("tool.start", sid, index)
    mark_a, mark_record = len(first.events), len(run.record)
    result = call(second, "session.steer", sid, execution_generation=generation, text="STEER from viewer b")
    assert result["status"] != "rejected", f"steer rejected: {result}"
    complete(first, sid, index)
    first.pump(2)
    frames = [e for e in run.record[mark_record:] if e["viewer"] == "a" and e["dir"] == "recv"]
    named = sorted({e["frame"].get("params", {}).get("type", "reply") for e in frames
                    if "STEER" in json.dumps(e["frame"]) and e["frame"].get("method") == "event"})
    stored = [brief(r) for r in rows(first, sid)]
    assert "user/steer" in stored, stored
    types = [e["type"] for e in first.events[mark_a:] if e.get("session_id") == sid]
    return (f"after b steered, a got {' '.join(dict.fromkeys(types))}; "
            f"frames on a that carry the steer text: {named or 'none'}")


def working_state(run):
    gateway = run.connect()
    chat = next(p for p in gateway.call("profiles.list", {})["profiles"] if p["name"] == PROFILE)
    chat_id = chat["canonical_session"]
    chat_id = chat_id if isinstance(chat_id, str) else chat_id.get("session_id") or chat_id["id"]
    call(gateway, "session.resume", chat_id)
    sid = new_session(gateway)
    index, _ = start_turn(gateway, sid, "Work. [[tool 6 | Running.]] [[say Done.]]")
    gateway.event("tool.start", sid, index)
    live = active(gateway)
    complete(gateway, sid, index)
    assert live[sid]["status"] == "working", f"running session is {live[sid]['status']}"
    assert chat_id in live, f"the resumed bot chat is not listed: {sorted(live)}"
    assert live[chat_id]["status"] != "working", "the bot chat shows as working"
    return f"session working, bot chat {live[chat_id]['status']}"


def reconnect(run):
    first = run.connect("a")
    sid = new_session(first)
    index, _ = start_turn(first, sid, "Talk. [[stream 30 0.2]]")
    first.wait(lambda: True if sum(e["type"] == "message.delta" for e in first.events[index:]) >= 5 else None,
               20, "five deltas")
    seen = [e for e in first.events if e.get("session_id") == sid]
    last, epoch = seen[-1]["seq"], seen[-1]["replay_epoch"]
    first.socket.socket.shutdown(socket.SHUT_RDWR)
    time.sleep(2)

    second = run.connect("b")
    hello = second.call("client.hello", {"capabilities": {"server_requests": True}, "replay_epoch": epoch,
                                         "watermarks": {sid: last}, "session_epochs": {sid: epoch},
                                         "session_profiles": {sid: PROFILE}})
    replay = call(second, "session.events.since", sid, last_seen=last, replay_epoch=epoch)
    second.pump(1)
    unasked = [e for e in second.events if e.get("session_id") == sid]
    snapshot = call(second, "session.resume", sid)
    held = [m.get("role") for m in snapshot["messages"]]
    if snapshot["running"]:
        complete(second, sid)
    live = [e["seq"] for e in second.events if e.get("session_id") == sid]
    later = call(second, "session.events.since", sid, last_seen=last, replay_epoch=epoch)
    assert not later["truncated"], "replay was truncated"
    numbers = [e["seq"] for e in later["events"]]
    assert numbers and numbers == sorted(set(numbers)) and numbers[0] > last, f"replayed seqs: {numbers}"
    assert numbers[-1] == later["latest_seq"], f"replay stops at {numbers[-1]} of {later['latest_seq']}"
    done = next(e for e in later["events"] if e["type"] == "message.complete")
    assert rebuild([*seen, *later["events"]]).strip() == done["payload"]["text"].strip(), \
        "replay does not rebuild the reply"
    return (f"dropped at seq {last}; hello replayed {len(hello.get('per_session_replay') or [])} session(s); "
            f"events.since gave {replay['count']} event(s) up to seq {replay['latest_seq']}; {len(unasked)} live "
            f"events before session.resume, live from seq {live[0] if live else None} after it; snapshot "
            f"running={snapshot['running']} rows {held} inflight={'inflight' in snapshot}; replay of seq "
            f"{last + 1}..{numbers[-1]} is {len(numbers)} events, reply rebuilt by offset")


def rebuild(events):
    """The reply from its deltas, placed by offset: a replay may merge several deltas into one."""
    text = ""
    for event in events:
        if event["type"] != "message.delta":
            continue
        offset = event["payload"]["offset"]
        assert offset <= len(text), f"the reply has a hole before offset {offset} (seq {event['seq']})"
        text = text[:offset] + event["payload"]["text"]
    return text


SCENARIOS = [("a", "sign-in", sign_in), ("b", "plain-turn", plain_turn), ("c", "steer", steer),
             ("d", "queue", queue), ("e", "held-queue", held_queue), ("f", "approval", approval),
             ("g", "question", question), ("h", "two-viewers", two_viewers),
             ("i", "working-state", working_state), ("j", "reconnect", reconnect),
             ("k", "requests", requests), ("l", "redirect", redirect)]


# --- runner ---------------------------------------------------------------------------------

def scrub(line, rig):
    """Fixtures go into the repository: no local paths, user name or host name."""
    for found, shown in ((rig["home"], "<rig-home>"), (str(REPO), "<repo>"),
                         (pwd.getpwuid(os.getuid()).pw_dir, "<user-home>"),
                         (socket.gethostname(), "<host>"), (os.uname().release, "<kernel>")):
        # Some fields (a project's "mergeKey") drop the leading slash of a path.
        line = line.replace(found, shown).replace(found.lstrip("/"), shown)
    return line


def main(argv):
    if not argv:
        raise SystemExit(__doc__)
    path = REPO / ".rig" / "homes" / argv[0] / "rig.json"
    rig = json.loads(path.read_text()) if path.exists() else {}
    if not rig.get("ready"):
        raise SystemExit(f"smoke: no rig named {argv[0]} is up")
    if sys.executable != rig["python"]:
        os.execve(rig["python"], [rig["python"], "-B", __file__, *argv],
                  {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"})

    global CLIENT, Gateway
    from client import CLIENT, Gateway

    out = REPO / "fixtures" / rig["version"]
    out.mkdir(parents=True, exist_ok=True)
    failed = 0
    for letter, name, scenario in SCENARIOS:
        if argv[1:] and letter not in argv[1:]:
            continue
        run = Run(rig)
        try:
            word, reason = "PASS", scenario(run)
        except Skip as exc:
            word, reason = "SKIP", str(exc)
        except Exception as exc:
            word, reason, failed = "FAIL", f"{type(exc).__name__}: {exc}", failed + 1
        finally:
            run.close()
        with open(out / f"{letter}-{name}.jsonl", "w") as handle:
            handle.writelines(scrub(json.dumps(entry), rig) + "\n" for entry in run.record)
        print(f"{word} {letter} {name}: {' '.join(reason.split())}", flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
