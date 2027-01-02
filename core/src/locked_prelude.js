(() => {
  "use strict";
  const host = window.ortzi;
  const parent = window.parent !== window ? window.parent : null;
  const post = (message) => {
    try {
      if (host && typeof host.postMessage === "function") host.postMessage(JSON.stringify(message));
      else if (parent) parent.postMessage(message, "*");
    } catch (_) {}
  };
  const waiting = new Map();
  let next = 0;
  const heard = (data) => {
    if (!data || data.ortzi !== "sent") return;
    const done = waiting.get(data.id);
    if (!done) return;
    waiting.delete(data.id);
    done(data.ok === true ? { ok: true } : { ok: false, error: String(data.error || "refused") });
  };
  if (host) {
    host.onmessage = (event) => { try { heard(JSON.parse(event.data)); } catch (_) {} };
  }
  window.addEventListener("message", (event) => { if (parent && event.source === parent) heard(event.data); });
  const send = (text) => {
    if (typeof text !== "string" || !text.trim()) return Promise.resolve({ ok: false, error: "There is nothing to send" });
    if (text.length > 500) return Promise.resolve({ ok: false, error: "It is longer than 500 characters" });
    const id = ++next;
    post({ ortzi: "send", id, text });
    return new Promise((done) => {
      waiting.set(id, done);
      setTimeout(() => { if (waiting.delete(id)) done({ ok: false, error: "No answer" }); }, 5000);
    });
  };
  Object.defineProperty(window, "hermes", { value: Object.freeze({ send, maxLength: 500 }) });
  document.addEventListener("click", (event) => {
    const at = event.target && event.target.closest ? event.target : null;
    const asks = at && at.closest("[data-hermes-send]");
    if (asks) { event.preventDefault(); send(asks.getAttribute("data-hermes-send") || ""); return; }
    // In a frame, a link that he presses goes to the window, which opens it outside. A web view
    // of its own (the phone) sees the press itself, and the link goes on.
    const link = !host && at && at.closest("a[href]");
    if (link && /^https?:/i.test(link.href)) { event.preventDefault(); post({ ortzi: "link", href: link.href }); }
  }, true);
  document.addEventListener("securitypolicyviolation", (event) => {
    try {
      const url = new URL(event.blockedURI);
      if (/^(https?|wss?):$/.test(url.protocol)) post({ ortzi: "blocked", host: url.host, secure: /^(https|wss):$/.test(url.protocol) });
    } catch (_) {}
  });
  // What no content policy closes: peer connections, and the windows of frames that have them.
  for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel", "RTCIceCandidate", "RTCSessionDescription", "RTCRtpSender", "RTCRtpReceiver"]) {
    try { Object.defineProperty(window, name, { value: undefined, configurable: false, writable: false }); } catch (_) {}
  }
  for (const kind of [window.HTMLIFrameElement, window.HTMLFrameElement, window.HTMLObjectElement, window.HTMLEmbedElement]) {
    for (const field of ["contentWindow", "contentDocument"]) {
      try { if (kind) Object.defineProperty(kind.prototype, field, { get: () => null, configurable: false }); } catch (_) {}
    }
  }
  // A frame of its own runs scripts without this head: it is taken out as soon as it is put in,
  // before its page loads. So is one in a shadow root, which a document observer does not see.
  const FRAMES = "iframe,frame,object,embed,portal,fencedframe";
  const sweep = (records) => {
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (node.nodeType !== 1) continue;
        if (node.matches(FRAMES)) node.remove();
        else for (const inner of node.querySelectorAll(FRAMES)) inner.remove();
      }
    }
  };
  const watchFrames = (root) => new MutationObserver(sweep).observe(root, { childList: true, subtree: true });
  watchFrames(document);
  const attach = Element.prototype.attachShadow;
  try {
    Object.defineProperty(Element.prototype, "attachShadow", {
      value: function (init) { const root = attach.call(this, init); watchFrames(root); return root; },
      configurable: false, writable: false,
    });
  } catch (_) {}
  for (const [owner, name] of [[Element.prototype, "setHTMLUnsafe"], [ShadowRoot.prototype, "setHTMLUnsafe"], [Document, "parseHTMLUnsafe"]]) {
    try { if (owner && name in owner) Object.defineProperty(owner, name, { value: undefined, configurable: false, writable: false }); } catch (_) {}
  }
  const size = () => {
    const body = document.body;
    if (!body) return;
    post({ ortzi: "size", height: Math.ceil(Math.max(body.scrollHeight, body.getBoundingClientRect().height)) });
  };
  const watch = () => {
    size();
    if (window.ResizeObserver && document.body) new ResizeObserver(size).observe(document.body);
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch);
  else watch();
  window.addEventListener("load", size);
})();
