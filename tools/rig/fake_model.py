#!/usr/bin/env python3
"""Scripted OpenAI-compatible model for rig gateways. Loopback only, stdlib only.

A test scripts a turn through the prompt text. Each ``[[...]]`` marker is one model call, served
in order; ``docs/rig.md`` has the grammar. Usage: fake_model.py <port> <requests.jsonl>
"""

import json
import re
import shlex
import shutil
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

MODEL = "fake-model"
STAND_IN = Path(__file__).resolve().parent / "bin" / "sudo"
# What the rig's browser opens: a form to sign in with, and one for a one-time code.
PAGES = {
    "/login": b"<!doctype html><title>Example sign-in</title><form><input name=email type=email>"
              b"<input name=password type=password></form>",
    "/code": b"<!doctype html><title>Example code</title><form><input name=otp autocomplete=one-time-code></form>",
}
STEP = re.compile(r"\[\[(say|stream|tool|later|run|ask|pick|print|dm|echo|key|sudo|vault|page|write|background|delegate|together|fail|connect|preview)\b([^\]]*)\]\]")
ECHO_CHARS = 1500
STEER_LEAD = "[OUT-OF-BAND USER MESSAGE"
# Not steps: they change how a call is answered, for a compaction of the chat.
BIG_PROMPT = "[[big]]"
SLOW_SUMMARY = re.compile(r"\[\[summary (\d+(?:\.\d+)?)\]\]")
BIG_PROMPT_TOKENS = 128000
MAX_SUMMARY_SECONDS = 60.0
CHUNK_CHARS = 8
MAX_STREAM_CHUNKS = 400
MAX_DELAY_SECONDS = 5.0
MAX_TOOL_SECONDS = 60.0
MAX_PRINT_KB = 40
PRINT_LINE_BYTES = 36
TOOL_EXCERPT_CHARS = 300


def text_of(message):
    content = message.get("content")
    if isinstance(content, list):
        return "".join(part.get("text", "") for part in content if isinstance(part, dict))
    return content or ""


def got(messages):
    """What the newest prompt holds: its words and how many pictures."""
    content = next((m.get("content") for m in reversed(messages) if m.get("role") == "user"), "")
    parts = content if isinstance(content, list) else []
    pictures = sum(1 for part in parts if isinstance(part, dict) and part.get("type") == "image_url")
    words = " ".join(STEP.sub("", text_of({"content": content})).split())
    return f"rig: got {pictures} pictures and: {words[:ECHO_CHARS]}"


def script_of(messages):
    """(steps, model calls already made) for the newest prompt. Steers are not prompts."""
    for index in range(len(messages) - 1, -1, -1):
        message = messages[index]
        if message.get("role") != "user" or STEER_LEAD in text_of(message):
            continue
        done = sum(1 for later in messages[index + 1:] if later.get("role") == "assistant")
        return STEP.findall(text_of(message)), done
    return [], 0


def summary_delay(messages):
    """The seconds that the newest `[[summary N]]` of the chat asks a call without tools to take."""
    asked = [found for message in messages for found in SLOW_SUMMARY.findall(text_of(message))]
    return min(float(asked[-1]), MAX_SUMMARY_SECONDS) if asked else 0.0


def prompt_tokens(messages):
    """What a scripted call says its prompt took: a lot for the first call of a `[[big]]` prompt."""
    prompt = next((text_of(m) for m in reversed(messages)
                   if m.get("role") == "user" and STEER_LEAD not in text_of(m)), "")
    return BIG_PROMPT_TOKENS if BIG_PROMPT in prompt and script_of(messages)[1] == 0 else 100


def plan(messages):
    """What the model answers: {"chunks", "delay"} and optionally {"tool": (name, args)}."""
    steps, done = script_of(messages)
    if done >= len(steps):
        last = next((text_of(m) for m in reversed(messages) if m.get("role") == "tool"), "")
        # The gateway wraps what came from a page in a warning to the model: the reply says what is inside.
        last = last.split("\n\n", 1)[-1] if last.startswith("<untrusted_tool_result") else last
        reply = f"rig: done. last tool said: {last[:TOOL_EXCERPT_CHARS]}" if last else "rig: done."
        return {"chunks": split(reply), "delay": 0.0}
    kind, rest = steps[done]
    args = [part.strip() for part in rest.split("|")]
    if kind == "say":
        return {"chunks": split(rest.strip()), "delay": 0.0}
    if kind == "echo":
        return {"chunks": split(got(messages)), "delay": 0.0}
    if kind == "stream":
        count, delay = rest.split()
        chunks = [f"part{i} " for i in range(1, min(int(count), MAX_STREAM_CHUNKS) + 1)]
        return {"chunks": chunks, "delay": min(float(delay), MAX_DELAY_SECONDS)}
    text = split(args[1]) if kind in ("tool", "run", "print") and len(args) > 1 else []
    if kind == "print":
        # A tool with output of about this many kilobytes.
        lines = min(int(args[0]), MAX_PRINT_KB) * 1024 // PRINT_LINE_BYTES
        command = f"seq -f 'line %06g of the rig tool output' 1 {lines}"
        return {"chunks": text, "delay": 0.0, "tool": ("terminal", {"command": command})}
    if kind == "tool":
        seconds = min(float(args[0]), MAX_TOOL_SECONDS)
        command = f"sleep {seconds:g} && echo rig-tool-finished"
        return {"chunks": text, "delay": 0.0, "tool": ("terminal", {"command": command})}
    if kind == "dm":
        # One bot messages another one; only a bot chat has the tool.
        args = {"target": args[0], "message": args[1], "expects_reply": True}
        return {"chunks": [], "delay": 0.0, "tool": ("message_agent", args)}
    if kind == "later":
        # A background process: when it ends the gateway writes a note of it as the user's turn.
        seconds = min(float(args[0]), MAX_TOOL_SECONDS)
        command = f"sleep {seconds:g} && echo rig-process-finished"
        args = {"command": command, "background": True, "notify_on_complete": True}
        return {"chunks": [], "delay": 0.0, "tool": ("terminal", args)}
    if kind == "background":
        # A process with any command, of any length and several lines. It may hold no "]".
        args = {"command": rest.strip(), "background": True}
        return {"chunks": [], "delay": 0.0, "tool": ("terminal", args)}
    if kind == "run":
        # The only destructive-looking command the rig can produce: a relative scratch name that
        # does not exist, so an allowed run removes nothing.
        target = "./ortzi-rig-scratch-" + re.sub(r"[^a-z0-9]", "", args[0].lower())[:32]
        return {"chunks": text, "delay": 0.0, "tool": ("terminal", {"command": f"rm -rf {shlex.quote(target)}"})}
    if kind == "key":
        # A skill of the rig that lacks its key: opening it asks for the value.
        return {"chunks": [], "delay": 0.0, "tool": ("skill_view", {"name": f"rig-key-{int(args[0])}"})}
    if kind == "connect":
        return {"chunks": [], "delay": 0.0, "tool": ("manage_connections", connect_call(args))}
    if kind == "sudo":
        return {"chunks": [], "delay": 0.0, "tool": ("terminal", {"command": sudo_command(args[0])})}
    if kind == "vault":
        return {"chunks": [], "delay": 0.0, "tool": ("browser_vault", vault_call(args[0]))}
    if kind == "page":
        # Opens a page of this server in the rig's browser: `login` or `code`.
        code = f"new_tab('http://127.0.0.1:{sys.argv[1]}/{args[0]}')\nwait_for_load()\nprint('opened')"
        return {"chunks": [], "delay": 0.0, "tool": ("browser_exec", {"code": code})}
    if kind == "delegate":
        # Sub-agents: `GOAL | SECONDS`, more of them parted by `||`. `fail` for the seconds makes one fail.
        # A third part is what that one says before its seconds.
        tasks = []
        for part in rest.split("||"):
            goal, seconds, *first = [piece.strip() for piece in part.split("|")]
            said = "".join(f" | {words}" for words in first)
            script = ("[[fail]]" if seconds == "fail"
                      else f"[[tool {float(seconds):g}{said}]] [[say Checked. {goal}.]]")
            tasks.append({"goal": goal, "context": script})
        return {"chunks": [], "delay": 0.0, "tool": ("delegate_task", {"tasks": tasks})}
    if kind == "together":
        # Several calls in one answer of the model, parted by `||`. The gateway runs reads and searches
        # at once, and commands one after the other.
        calls = [part.strip().split(" ", 1) for part in rest.split("||")]
        return {"chunks": [], "delay": 0.0, "tools": [together_call(tool, what) for tool, what in calls]}
    if kind == "fail":
        # `STATUS | MESSAGE | SECONDS`, each of them optional: the seconds are the wait it names.
        status, said, wait = (args + ["", ""])[:3]
        refusal = (int(status or 400), said or "rig: refused", int(wait or 0))
        return {"chunks": [], "delay": 0.0, "refuse": refusal}
    if kind == "preview":
        # Opens a page in the client: `URL | LABEL`. Hermes defers `desktop_preview` behind `tool_call`.
        opened = {"action": "open", "url": args[0]}
        if len(args) > 1 and args[1]:
            opened["label"] = args[1]
        call = {"calls": [{"name": "desktop_preview", "arguments": opened}]}
        return {"chunks": [], "delay": 0.0, "tool": ("tool_call", call)}
    if kind == "write":
        call = {"path": args[0], "content": args[1] if len(args) > 1 else "rig\n"}
        return {"chunks": [], "delay": 0.0, "tool": ("write_file", call)}
    # `ask` and `pick`: a question, or several that `||` parts. `pick` takes more than one choice.
    questions = [[part.strip() for part in asked.split("|")] for asked in rest.split("||")]
    asked = [{"question": q[0], "choices": q[1:], "multi_select": kind == "pick"} for q in questions]
    return {"chunks": [], "delay": 0.0, "tool": ("clarify", {"questions": asked})}


def sudo_command(name):
    """A command with `sudo` for the rig's stand-in (`bin/sudo`). Without a name it only says which `sudo`
    the shell of the bot finds. This process has the environment and the limits of the gateway: when the
    stand-in is not the one that would run, or the real one could work, there is no command with `sudo`."""
    if not name:
        return "type -P sudo; grep NoNewPrivs /proc/self/status"
    limits = Path("/proc/self/status").read_text()
    if shutil.which("sudo") != str(STAND_IN) or "NoNewPrivs:\t1" not in limits:
        return "echo rig: refused, the stand-in for sudo is not in place"
    return "sudo cat /etc/rig-" + re.sub(r"[^a-z0-9]", "", name.lower())[:32] + ".conf"


def together_call(tool, what):
    """One call of `[[together]]`: `run COMMAND`, `read PATH` or `search WORDS`."""
    name, field = {"run": ("terminal", "command"), "read": ("read_file", "path"),
                   "search": ("search_files", "pattern")}[tool]
    return name, {field: what.strip()}


def vault_call(action):
    """`unlock` asks for a master password. `save_login` and `enter_code` need the rig's browser, and
    `preview` asks for the login in the window of the desktop app, which only that app can show."""
    if action == "unlock":
        return {"action": action, "backend": "bitwarden"}
    if action == "preview":
        return {"action": "save_login", "target": "preview"}
    return {"action": action, "target": "browser"}


def connect_call(args):
    """`NAME | ENV ...` installs the rig's stdio MCP stand-in (`bin/mcp-rig`). `ACTION NAME` runs
    `enable`, `disable`, `remove`, or `rotate` (`authorize`) on a configured MCP server."""
    head = args[0].split()
    steps = {"enable": "enable", "disable": "disable", "remove": "remove", "rotate": "authorize"}
    if len(head) == 2 and head[0] in steps and len(args) == 1:
        return {"action": steps[head[0]], "connectors": [{"name": head[1], "mcp": True}]}
    name = args[0]
    env_keys = [part for part in args[1:] if part]
    target = {"name": name, "mcp": True, "command": "mcp-rig"}
    if env_keys:
        target["args"] = env_keys
        target["env_keys"] = env_keys
    return {"action": "install", "connectors": [target]}


def split(text):
    return [text[i:i + CHUNK_CHARS] for i in range(0, len(text), CHUNK_CHARS)]


class Handler(BaseHTTPRequestHandler):
    log_path = None
    lock = threading.Lock()

    def _json(self, payload, status=200, headers={}):
        body = json.dumps(payload).encode()
        self.send_response(status)
        for name, value in headers.items():
            self.send_header(name, value)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if (page := PAGES.get(self.path)) is not None:
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(page)))
            self.end_headers()
            self.wfile.write(page)
            return
        self._json({"object": "list", "data": [{"id": MODEL, "object": "model", "context_length": 131072}]})

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
        messages = request.get("messages") or []
        # Requests without tools are auxiliary calls (titles, summaries): never a scripted step.
        main = bool(request.get("tools"))
        answer = plan(messages) if main else {"chunks": ["ok"], "delay": 0.0}
        with self.lock, open(self.log_path, "a", encoding="utf-8") as log:
            log.write(json.dumps({"t": time.time(), "path": self.path, "main": main, "messages": len(messages),
                                  "last_role": messages[-1].get("role") if messages else None,
                                  "tool": answer.get("tool", [None])[0]}) + "\n")
        if refusal := answer.get("refuse"):
            status, said, wait = refusal
            headers = {"Retry-After": str(wait)} if wait else {}
            return self._json({"error": {"message": said}}, status, headers)
        wanted = answer.get("tools") or ([answer["tool"]] if "tool" in answer else [])
        calls = [{"id": f"call_rig_{time.time_ns()}_{index}", "type": "function",
                  "function": {"name": name, "arguments": json.dumps(args)}}
                 for index, (name, args) in enumerate(wanted)]
        finish = "tool_calls" if calls else "stop"
        used = prompt_tokens(messages) if main else 100
        usage = {"prompt_tokens": used, "completion_tokens": 20, "total_tokens": used + 20}
        if not main:
            time.sleep(summary_delay(messages))
        if not request.get("stream"):
            time.sleep(answer["delay"] * len(answer["chunks"]))
            message = {"role": "assistant", "content": "".join(answer["chunks"])}
            if calls:
                message["tool_calls"] = calls
            return self._json({"id": "rig", "object": "chat.completion", "created": 0, "model": MODEL,
                               "usage": usage,
                               "choices": [{"index": 0, "message": message, "finish_reason": finish}]})
        try:
            self._stream(answer, calls, finish, usage)
        except (BrokenPipeError, ConnectionResetError):
            pass  # an interrupted turn closes the stream

    def _stream(self, answer, calls, finish, usage):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()

        def send(delta, finish_reason=None, **extra):
            chunk = {"id": "rig", "object": "chat.completion.chunk", "created": 0, "model": MODEL,
                     "choices": [{"index": 0, "delta": delta, "finish_reason": finish_reason}], **extra}
            self.wfile.write(f"data: {json.dumps(chunk)}\n\n".encode())
            self.wfile.flush()

        send({"role": "assistant", "content": ""})
        for piece in answer["chunks"]:
            time.sleep(answer["delay"])
            send({"content": piece})
        if calls:
            send({"tool_calls": [{"index": index, **call} for index, call in enumerate(calls)]})
        send({}, finish, usage=usage)
        self.wfile.write(b"data: [DONE]\n\n")

    def log_message(self, format, *args):
        pass


def main():
    port, Handler.log_path = int(sys.argv[1]), sys.argv[2]
    ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()


if __name__ == "__main__":
    main()
