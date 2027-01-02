# Video and sound play in the chat, and richer replies

Decided by the owner on 2027-01-02, from the approved demo. HTML widgets and pages (`::preview`,
`.html`) come in a later pull request. The demo's text viewer was not chosen: Markdown, CSV, text,
code, PDF and Office files open in the system's app as before.

## Players

- **What plays is decided by each app,** by the ending of the file, as its own player plays it.
  - Mac: MP4, M4V, QuickTime, WebM video; MP3, M4A, AAC, WAV, Ogg, Opus, FLAC, WebA sound. The page
    asks WebKit (`canPlayType` with the type that the core gives) and keeps a chip when it says no.
    WebKit's answer for Ogg, Opus and WebM depends on the version of macOS, and there was no Mac to
    try it on: a bot's `.ogg` speech plays where WebKit plays it and is a chip elsewhere.
  - Phone: MP4, M4V, 3GP, WebM, Matroska video; MP3, M4A, AAC, WAV, Ogg, Opus, FLAC, AMR sound: what
    Android's `MediaPlayer` plays on every version from 9 on. QuickTime is left out: Android does
    not promise it.
  - A file that fails at play time says why ("Its format does not play here", "It could not be
    decoded", "It did not load") over the chip that opens it as before.
- **Getting the bytes.** The file goes to the app's cache by `getFile`, once; the cache is emptied
  at each start as before. On the Mac the page gets an address of the app's own protocol
  (`media://localhost/<token>`, WebView2 `http://media.localhost/<token>`) from the command
  `media_file`. The token is random and names no path; the protocol answers `Range` requests,
  at most 1 MiB an answer (`keep::piece_of`). The window's content policy gains only
  `media-src media: http://media.localhost`. The dev bridge (`ortzi serve`) does the same with
  `mediaFile` and a second local port. The phone plays the cached file with `MediaPlayer`.
- **When.** A video of at most 20 MB that is in sight gets its first frame and length at once. A
  larger one, or one whose size is not known yet, shows its name and size until the press. A sound
  gets nothing before the press and shows its size.
- **The box of a video is always 16 by 9** (the video fits inside it), so the chat never moves when
  a size comes. A tall phone video has bands at its sides.
- **One thing plays at a time.** Leaving the chat stops it. Mac: the window losing focus or being
  hidden stops it. Phone: `ON_STOP` stops it, audio focus is asked for and lost focus pauses, and a
  player that scrolls out of the list is released (a sound that plays stops when its row leaves).
- **Save** is the save icon as on any file: at the top right of a video (Mac on hover), at the end
  of a sound.
- **Full screen.** Mac: the element's full screen (WebKit's video full screen as a fallback), not
  tried in a real WKWebView. Phone: a full-screen dialog with the same player.

## Replies

- **Formulas are found by the core** (`core/src/math.rs`), so both apps agree: `$…$` in a line with
  a non-space inside both signs, the closing `$` not followed by a letter, digit or `$`, the opening
  one not after a letter, digit, `/` or `\`, at most 240 bytes; `$$…$$` on lines of its own is a
  block. Money ("$5 and $10"), shell variables and paths stay text; code is never read. The core
  draws a formula in a line as code beginning with U+E000 and a block as a fenced `math` block; the
  text that is copied, read aloud and found keeps what the bot wrote. While a reply streams, a `$`
  that may still open a formula holds back the rest of its line (at most 240 bytes), so nothing
  turns from text into a formula; both apps' pacing also stops before a formula, never inside.
- **Renderers.** Mac: Temml 0.14 (MIT) turns TeX into MathML, which WebKit draws with the system's
  math font; it adds about 160 KB to the bundle (45 KB compressed), no fonts. Phone: a TeX subset
  drawn by the app (`TexLite.kt`), nothing added to the APK but its own code: letters, Greek,
  symbols, scripts, `\frac` (stacked in a block, `a/b` in a line), `\sqrt`, `\text`, `\mathbb`,
  accents. It cannot draw matrices, environments, alignments or commands that it does not know;
  such a formula stays as written. JLaTeXMath was not taken: its licence is the GPL.
- **Task lists** are read only. **Callouts** `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`,
  `[!CAUTION]` are a bar in ink and the word, as the demo.
- **Code colour** is one rule on both apps (`codeColour.ts`, `CodeColour.kt`): words that a
  language keeps and the keys of a configuration file bold, strings and numbers Ink 2, comments
  Ink 3. No language is needed; copy gives the plain code.
- `[[audio_as_voice]]` and `[[as_document]]` never show, also not by halves while streaming; in
  code they stay. A Markdown link to a file of the gateway (`/abs`, `~/`, `file:///abs`, with `%20`
  read in `file://` only) is a named file under its paragraph, as `MEDIA:` is.
- A link (not a `MEDIA:` tag) is a file only when its address has an ending that files have (the
  core's list of known endings, `files::is_known`). `[settings](/settings)` or
  `[API](/api/v1/users)` is a route of a web app: it stays as the bot wrote it, and never shows as
  "No longer on the gateway". A tag names a file whatever its ending. `.wmv` joined the known
  endings (`video/x-ms-wmv`, opened in the system's app), so a bot's WMV is a file.
