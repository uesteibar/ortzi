"""A small ``hermes-gateway-v1`` client for the rig's seed and smoke. Records every frame.

Needs ``websockets``, which a rig's own virtual environment has.
"""

from __future__ import annotations

import json
import time
import urllib.parse
import urllib.request

from websockets.exceptions import ConnectionClosed
from websockets.sync.client import connect

SUBPROTOCOL = "hermes-gateway-v1"
CLIENT = {"name": "ortzi", "version": "0.0.0", "kind": "rig"}
UNSUPPORTED = -32601


class RpcError(Exception):
    def __init__(self, method, error):
        super().__init__(f"{method}: {error.get('code')} {error.get('message')} {error.get('data') or ''}".strip())
        self.error = error


class Timeout(Exception):
    pass


class Gateway:
    """One socket. ``record`` is a list that receives ``{"viewer", "dir", "frame"}`` entries."""

    def __init__(self, rig, record=None, viewer="a"):
        self.rig, self.viewer = rig, viewer
        self.record = record if record is not None else []
        self.events = []
        self.requests = []
        self._replies = {}
        self._next_id = 0
        url = f"{rig['ws_url']}?token={urllib.parse.quote(rig['auth']['token'])}"
        self.socket = connect(url, subprotocols=[SUBPROTOCOL], proxy=None, max_size=32 * 1024 * 1024,
                              open_timeout=30)
        self.subprotocol = self.socket.subprotocol

    def close(self):
        self.socket.close()

    def _send(self, frame):
        self.record.append({"viewer": self.viewer, "dir": "send", "frame": frame})
        self.socket.send(json.dumps(frame))

    def _read(self, timeout):
        """Take one frame off the socket and file it. False when none arrived in *timeout*."""
        try:
            raw = self.socket.recv(timeout=max(timeout, 0))
        except TimeoutError:
            return False
        frame = json.loads(raw)
        self.record.append({"viewer": self.viewer, "dir": "recv", "frame": frame})
        if frame.get("method") == "event":
            self.events.append(frame["params"])
        elif "method" in frame and "id" in frame:
            # A server request. The rig's client offers none, as the research advises.
            self.requests.append(frame)
            self._send({"jsonrpc": "2.0", "id": frame["id"],
                        "error": {"code": UNSUPPORTED, "message": "not supported by the rig client"}})
        elif "id" in frame:
            self._replies[frame["id"]] = frame
        return True

    def pump(self, seconds):
        deadline = time.monotonic() + seconds
        while self._read(deadline - time.monotonic()) and time.monotonic() < deadline:
            pass

    def wait(self, check, timeout, what):
        deadline = time.monotonic() + timeout
        while True:
            found = check()
            if found is not None:
                return found
            if not self._read(deadline - time.monotonic()) and time.monotonic() >= deadline:
                raise Timeout(f"no {what} within {timeout}s")

    def send_call(self, method, params=None):
        self._next_id += 1
        ident = f"{self.viewer}{self._next_id}"
        self._send({"jsonrpc": "2.0", "id": ident, "method": method, "params": params or {}})
        return ident

    def call(self, method, params=None, timeout=60):
        ident = self.send_call(method, params)
        reply = self.wait(lambda: self._replies.pop(ident, None), timeout, f"reply to {method}")
        if "error" in reply:
            raise RpcError(method, reply["error"])
        return reply["result"]

    def event(self, kind, session=None, after=0, timeout=60, where=None):
        """The first event of *kind* at index >= *after*, and its index."""
        def check():
            for index in range(after, len(self.events)):
                event = self.events[index]
                if event.get("type") == kind and (session is None or event.get("session_id") == session) \
                        and (where is None or where(event.get("payload") or {})):
                    return index, event
            return None
        return self.wait(check, timeout, f"{kind} event")

    def rest(self, path):
        request = urllib.request.Request(self.rig["http_url"] + path,
                                         headers={"Authorization": f"Bearer {self.rig['auth']['token']}"})
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(request, timeout=30) as response:
            return json.load(response)


__all__ = ["CLIENT", "SUBPROTOCOL", "ConnectionClosed", "Gateway", "RpcError", "Timeout"]
