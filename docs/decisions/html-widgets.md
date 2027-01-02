# A bot's HTML: widgets and pages, locked

Decided by the owner on 2027-01-02: a bot's HTML widgets run in the chat and its pages open in
Ortzi, locked, and the internet is asked first. The look is in `docs/design.md` ("A bot's HTML");
the calls in `docs/seam.md`.

## What comes from the gateway (Hermes 1.1.3)

- **A widget** is an HTML file and the line `::preview{file="/abs/x.html"}` in the reply. The core
  makes it a `widget` part once the reply is whole, and reads the file through the gateway by the
  rules for files.
- **A page** is the tool `desktop_preview` with `action: "open"`. Hermes defers it behind
  `tool_call`, so it comes as `tool.start`/`tool.complete` of either name, and in history as a tool
  row of either name, with the url in `args.calls[].arguments`. The core places a `page` item where
  the call was, one a page a turn, as it places subagents. `preview.open` says the same and is not
  needed. `close` does nothing. A `MEDIA:` HTML file stays a chip.
- **A hidden turn** (`prompt.submit` with `display_kind: "hidden"`) leaves no user row: only a gap in
  the row ids. The core starts a turn there when an assistant row follows the last assistant row of
  a turn with a gap, and asks a hidden turn only when the chat is idle, so live and history read the
  same. It cannot tell a hidden turn from a row of another session between two rows of one turn
  with no tool call; none was seen. Measured on a 1.1.3 rig: hidden text `/new` runs as a turn, not
  a command.

## The lock

One policy for both apps, from the core (`locked::locked_page`):
`default-src 'none'`, inline scripts and styles, `data:`/`blob:` pictures, fonts and media, and
nothing else: no connection, frame, worker, object, form, base or manifest, and `sandbox
allow-scripts`, so the page has an opaque origin, no storage or cookies, no popup, no top
navigation, no download, no modal. `Permissions-Policy` refuses every device and
permission. Allow adds `https://<host>` to scripts, styles, pictures, fonts, media and connections
for that file, until Ortzi starts again. The core also keeps back links that connect before any
script runs (`preconnect`, `dns-prefetch`, `prefetch`, `prerender`, `preload`) and shadow roots
that the parser would make.

The head that the core puts before the page sets the theme and is the door: its size, what it asks
the bot, what the policy kept, and on the Mac a link that he pressed. It also takes out at once any
frame, object or embed that the page makes (in the document and in the shadow roots that scripts
make): such a frame would run scripts without this head.

**No content policy covers WebRTC.** A `srcdoc` frame inherits the policy and runs its own scripts,
and in Chromium a peer connection from it sent 12 UDP packets to the counter before frames were
taken out. So: frames are taken out before their page loads, the head removes the WebRTC
constructors, and each app removes them in every frame before any page script runs (Mac: Tauri's
`js_init_script_on_all_frames`, a `WKUserScript` for all frames; phone:
`addDocumentStartJavaScript` with `*`). CSP `webrtc 'block'` did nothing in Chromium and is not used.

### Mac

- The page is served by the app's own protocol `widget://localhost/<token>` in a frame with
  `sandbox="allow-scripts"` and `allow=""`. The window's content policy gains only
  `frame-src widget: http://widget.localhost`; scripts are not widened. A frame's navigation
  elsewhere (`location`, meta refresh) is refused twice: by that `frame-src`, and by the app's
  navigation handler, which wry calls for every frame.
- **Tauri's IPC.** Tauri counts every protocol that the app registers as the app's own
  (`Webview::is_local_url`), so the `widget:` origin passes its access list. What keeps a frame out
  is the invoke key: Tauri gives it, with `__TAURI_INTERNALS__`, to the main frame only
  (`for_main_frame_only: true` for every init script). wry hands on a frame's message to
  `window.webkit.messageHandlers.ipc` with that frame's URL; without the key Tauri drops it. A test
  proves both: from `widget://` without the key the call is dropped; with the key it would pass. The
  frame's policy refuses `ipc://` and `http://ipc.localhost`.
- His press: the window asks `navigator.userActivation.isActive` and that the frame has the focus.

### Phone

- Each widget is a `WebView` of its own that answers its own origin `https://widget.ortzi.invalid`
  with the page and both headers (`shouldInterceptRequest`). Every other request gets 403 unless it
  is `https` to a host that he allowed, and `blockNetworkLoads` is on until he allows one. No file
  or content access, no DOM storage, no window, no download, no geolocation; every permission is
  denied; a navigation goes nowhere, and a link that he pressed (`hasGesture`) opens outside.
- **The seal.** Every web view of the app reaches the network only through a proxy that leads
  nowhere (`127.0.0.1:1`, `ProxyController`, implicit loopback rules removed); the hosts that he
  allowed are its only bypass. On the emulator a `<link rel="preconnect">` that a script added made
  2 TLS connections to the counter, past `shouldInterceptRequest`, `blockNetworkLoads` and the
  policy; sealed, it made none. A widget runs only once the seal holds; a web view without
  `PROXY_OVERRIDE` shows the file chip. The bypass is the union of his allowed hosts, so a
  preconnect of one widget may reach a host that he allowed for another file; nothing loads from it.
- The door is `addWebMessageListener("ortzi", "*")`, read only from the main frame, with three
  messages: size, send and blocked. No `addJavascriptInterface`.
- His press is a touch or a key that the web view itself got; a script cannot make one. One ask a
  press, within 5 seconds.
- At most 3 web views run at once; another widget keeps its place and height. The web view's
  holder ignores `requestDisallowInterceptTouchEvent`, so a drag moves the chat.

## What stays open or unproven

- The font: the theme names Ortzi's font, but a frame of another origin cannot load the app's font
  file, so the system's sans shows.
- A hidden reply has another id in a client that did not ask it (`a:h:<row>` against
  `a:h:<submission>`). The order and the text are the same.
- Only a real Mac proves WebKit: the frame's policy and sandbox, the navigation handler for frames,
  `userActivation` across the frame, and `WKUserScript` in a `srcdoc` frame. The widget
  `html-locked-check` of the owner's brief tries each door there.
