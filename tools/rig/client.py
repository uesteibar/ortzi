"""A small ``hermes-gateway-v1`` client for the rig's seed and smoke. Records every frame.

Needs ``websockets``, which a rig's own virtual environment has.
"""

from __future__ import annotations

import base64
import hashlib
import json
import secrets
import time
import urllib.error
import urllib.parse
import urllib.request

from websockets.exceptions import ConnectionClosed
from websockets.sync.client import connect

SUBPROTOCOL = "hermes-gateway-v1"
TICKET_PROTOCOL = "hermes-gateway-ticket."
CLIENT = {"name": "ortzi", "version": "0.0.0", "kind": "rig"}
UNSUPPORTED = -32601
# The gateway sends the code back inside the sign-in's answer, so nothing listens here.
REDIRECT_URI = "http://127.0.0.1:1/callback"


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def _open(url, body=None, headers=None):
    """``(status, headers, body)`` of one request, direct and without following a redirect."""
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(url, data=data, headers={**(headers or {}),
                                     **({} if body is None else {"Content-Type": "application/json"})})
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), _NoRedirect)
    try:
        with opener.open(request, timeout=30) as response:
            return response.status, response.headers, response.read()
    except urllib.error.HTTPError as error:
        if 300 <= error.code < 400:
            return error.code, error.headers, b""
        raise


def sign_in(rig):
    """The bearer of a username and password sign-in: the gateway's native-app flow, no browser."""
    base, auth = rig["http_url"], rig["auth"]
    providers = json.loads(_open(f"{base}/api/auth/providers")[2])["providers"]
    provider = next(p["name"] for p in providers if p["supports_password"])
    verifier = secrets.token_urlsafe(48)
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    query = urllib.parse.urlencode({"provider": provider, "code_challenge": challenge,
                                    "code_challenge_method": "S256", "redirect_uri": REDIRECT_URI})
    _, headers, _ = _open(f"{base}/auth/native/authorize?{query}")
    cookie = "; ".join(c.split(";", 1)[0] for c in headers.get_all("set-cookie") or [])
    done = json.loads(_open(f"{base}/auth/password-login", headers={"Cookie": cookie},
                            body={"provider": provider, "username": auth["username"],
                                  "password": auth["password"]})[2])
    code = urllib.parse.parse_qs(urllib.parse.urlsplit(done["next"]).query)["code"][0]
    body = {"code": code, "code_verifier": verifier}
    return json.loads(_open(f"{base}/auth/native/token", body=body)[2])["access_token"]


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
        self.answers_requests = False
        self._replies = {}
        self._next_id = 0
        url, offered = rig["ws_url"], [SUBPROTOCOL]
        if rig["auth"]["type"] == "password":
            self.bearer = sign_in(rig)
            ticket = _open(f"{rig['http_url']}/api/auth/ws-ticket", body={},
                           headers={"Authorization": f"Bearer {self.bearer}"})[2]
            offered.append(TICKET_PROTOCOL + json.loads(ticket)["ticket"])
        else:
            self.bearer = rig["auth"]["token"]
            url = f"{url}?token={urllib.parse.quote(self.bearer)}"
        self.socket = connect(url, subprotocols=offered, proxy=None, max_size=32 * 1024 * 1024,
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
            self.requests.append(frame)
            # A server request. The rig's client offers none, unless a scenario answers them itself.
            if not self.answers_requests:
                self._send({"jsonrpc": "2.0", "id": frame["id"],
                            "error": {"code": UNSUPPORTED, "message": "not supported by the rig client"}})
        elif "id" in frame:
            self._replies[frame["id"]] = frame
        return True

    def answer(self, request, result):
        """Answer a server request. The record says that a value went, never which one."""
        frame = {"jsonrpc": "2.0", "id": request["id"], "result": result}
        shown = {**frame, "result": {**result, "value": "<value>"}} if result.get("value") else frame
        self.record.append({"viewer": self.viewer, "dir": "send", "frame": shown})
        self.socket.send(json.dumps(frame))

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
        return json.loads(_open(self.rig["http_url"] + path,
                                headers={"Authorization": f"Bearer {self.bearer}"})[2])


__all__ = ["CLIENT", "SUBPROTOCOL", "ConnectionClosed", "Gateway", "RpcError", "Timeout", "sign_in"]
