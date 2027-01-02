# The seam between the core and the shells

A shell draws view models and sends intents. It never sorts, merges or splits anything: every
list arrives in display order. Times are epoch milliseconds and the shell formats them. The types
are in `core/src/view.rs`, and their TypeScript form is in `core/bindings/ts/`.

## The public API

One handle, `OrtziCore`, and one listener, `CoreListener`.

| Call | Gives |
|---|---|
| `fixture(listener)` | the core on the fixture backend, in real time |
| `gateway(listener, url, token, folder?)` | the core on a Hermes gateway (`http` or `https`, session token). It returns at once. With `folder`, see "The kept roster" |
| `gatewayWithPassword(listener, url, username, password, folder?)` | the same, on a gateway that asks for a username and a password |
| `forgetRoster()` | deletes what was kept, and keeps nothing from now on. Call it when he disconnects |
| `forgetKeptRoster(folder)` | not on a core: deletes what was kept in `folder`, for a shell that has no core at hand. The phone calls it when he disconnects before its core is there |
| `wake()` | makes sure of the connection, now. Call it when he comes back to the app and when the network changes. See "On a gateway" |
| `retryConnection()` | he pressed "Retry" on an offline connection. See "On a gateway" |
| `pause()` / `resume()` | the app is not in front of him any more, and is again. See "A pause" |
| `refreshQuota()` | asks for a fresh reading of the quota. Call it when he opens the tally. See "The quota" |
| `roster()` | `Roster` |
| `conversation(id)` | `Conversation`, without opening it |
| `picture(id)` | `PictureContent`: the type and the content of a picture. See "Pictures" |
| `getFile(conversationId, itemId, fileId, path)` | writes a file of a message to `path`, **and waits**. Not over the bridge. See "Files and pictures of a message" |
| `stopFile(fileId)` | stops that |
| `showPicture(conversationId, itemId, fileId)` | reads a picture that is `unloaded` |
| `openConversation(id)` / `closeConversation(id)` | starts or stops the snapshot and patches |
| `loadOlder(id)` | adds the messages before the first one that shows. See "A long conversation" |
| `send(id, text, voice?, attachments?)` | message when idle, steer while a turn runs, answer to an open question, queued while any other request waits. With files, see "Attached files" |
| `queue(id, text)` | a message for after this turn |
| `editQueued(id, messageId, text)` / `removeQueued(id, messageId)` | |
| `stop(id)` / `resumeQueue(id)` | stop holds the queue |
| `answerApproval(id, requestId, decision)` | `deny`, `allowSession`, `allowOnce` |
| `answerQuestion(id, requestId, answer)` | one choice, or his own words |
| `answerChoices(id, requestId, choices)` | the choices that he picked, for a question with `multiSelect` |
| `answerSecret(id, requestId, value)` | what he typed into the masked field of a `secret`. Never empty |
| `answerLogin(id, requestId, identifier, password)` | for a `login` |
| `answerConnection(id, requestId, values)` | env values for a `connection` card (empty for a no-field approval). Over JSON each value travels as `Secret` |
| `skipRequest(id, requestId)` | goes on without what a `secret`, `login` or `connection` asks for |
| `setModel(id, modelId)` / `setEffort(id, effort)` | |
| `confirmModel(id)` | his yes to `composer.confirm`. Without a question it does nothing |
| `setApproval(id, approval)` | a row of `composer.approvals`. See "Approvals" |
| `renameSession(id, title)` | a new name for a session. See "A rename" for when it is refused |
| `archive(id)` / `restore(id)` | only an idle session can be archived |
| `setSessionPinned(id, pinned)` | pins or unpins a session. See "A pinned session" |
| `markUnread(id)` / `markRead(id)` | closing a conversation also marks it read |
| `draft(place)` | `Draft`: the new session screen |
| `createSession(place, text, modelId?, effort?, voice?, attachments?, approval?)` | the new conversation's id; it is opened already |
| `stopTask(conversationId, taskId)` | stops a running task. See "Tasks" |
| `search(query, commands?)` | `SearchResults`, grouped. See "The finder" |
| `searchMessages(query)` | asks for the chats in which the words were said. The rows come as `messagesFound`. See "What was said" |
| `findInChat(id, text)` | the ids of the loaded messages that hold the text, the newest first. See "What was said" |
| `findOlder(id, text, beyond?)` | the next older message that holds it, or `null`. It loads what it takes, **and waits** |
| `findMarks(texts, text)` | where the words are in each of `texts`, as `{from, to}` in UTF-16 units |
| `places(query)` | `Places` |
| `models(query, botId?, conversationId?, all?, inUse?)` | `ModelList` of the bot of the conversation, or of `botId` for a draft, with `inUse` the model that the draft holds. With neither, of every bot. See "The models that he keeps" |
| `setModelPrefs(prefs)` | what the device stored of his models, given at start. With nothing stored (`kept: null`, no efforts) it changes nothing |
| `keepModel(modelId, kept)` | puts a model on the list that he keeps, or takes it off |
| `setPinnedBots(botIds)` | the bots pinned to the top, in order. The shell keeps the list and gives it after each connect and on each change. Unknown ids are ignored |

The listener gets `rosterChanged(Roster)`, `conversationOpened(Conversation)`,
`conversationChanged(ConversationPatch)`, `modelPrefsChanged(ModelPrefs)` and
`messagesFound(FoundMessages)`. All five must be implemented. As a `Push` the last two are
`{"event":"modelPrefsChanged","payload":{…}}` and `{"event":"messagesFound","payload":{…}}`.

No method is asynchronous, and only `findOlder` and `getFile` wait: call them off the thread that draws. An intent changes the state and returns; what changed reaches the
listener in order, one call at a time, on a thread of the core or the caller's thread. A listener
may call the core. It must not throw.

Errors are `OrtziError`: `notFound{id}`, `refused{reason}` (the reason can be shown) and
`invalid{reason}` (the bridge could not read a request).

## Voice notes

`voice` is a recorded note: `VoiceNote { audioBase64, mimeType, seconds }`, or null. With one,
`text` is ignored. The core has the gateway transcribe the note with the bot's own speech-to-text,
then does what `send` or `createSession` does with the transcript as text, so a note during a
running turn is a steer.

- **It waits.** With a note, `send` may wait for the gateway, at most 25 seconds, and
  `createSession` that long and then for the session. Call them off the thread that draws.
- **Sends keep the order of the calls:** what is sent while a note is still being transcribed goes
  after it, whether or not the note is refused. A typed `send` or `queue` returns and shows at once,
  as the last item or queued message, and keeps its id when the note's item comes in above it; a
  `createSession` for the same place waits and sends into the note's session.
- A note that cannot be transcribed sends nothing and makes no session. The intent gives `refused`
  with `The gateway could not transcribe the note` (the bot has no speech-to-text, or the gateway
  failed) or `The note has no words`. The shell keeps the recording to try again.
- The message's item has `voiceSeconds` and `text` holds the transcript. **This holds only on the
  device that sent the note, for as long as its core lives.** The gateway stores only the text:
  after a restart, and on another device, it is a normal message.

## Attached files

`send` and `createSession` take `attachments: Attachment[]`: `{ name, mimeType, dataBase64 }`.
`text` may be empty. A message of his has `files: FileRef[]`, empty when none. See "Files and
pictures of a message".

- **Kind.** A PNG, JPEG, GIF or WebP, told by its content, is a picture: the model sees it.
  Anything else (also HEIC, audio and video) goes up as a document that the bot can read.
- **Order.** Pictures come before documents, in `files` too.
- **Sending** is like a voice note: the message shows at once, pending, and the call waits for the
  gateway. A file that does not go up sends nothing: the intent gives `refused` with a reason, and
  the shell keeps the files to try again or to discard.
- **Limits:** 10 files, 25 MB a picture, 128 MB a message. Over them the call is refused at once.
  A gateway may be set lower for a message, and refuses it then.
- **While a turn runs** a message with files is queued: a steer takes words only. While a
  question of the bot is open it is refused.
- **Later, and on another device,** the gateway stores only paths. The core reads them back into
  `files`, and asks for them as for those of a bot.

## Files and pictures of a message

**The parts.** `reply`, `peer`, `ran` and a subagent have `parts: Part[]` beside the text. Empty:
all of it is the text. Otherwise draw the parts, in their order, and not the text, which holds the
names of the files in their place. Copy, read aloud and the finder take the text.

| Part | What it is |
|---|---|
| `markdown { text }` | whole Markdown |
| `pictures { pictures: FileRef[] }` | one picture, or several with nothing between them. Without `image` one is on its way: hold its place |
| `file { file: FileRef }` | a chip, or a player for a video or a sound that the shell plays |
| `unloaded { id, label, reason, loads }` | a picture that is not there: of the web, or one that failed. `showPicture` reads it |
| `widget { file: FileRef, reads }` | a bot's HTML on a `::preview` line, once the reply is whole and when it runs (2 MiB at most, not gone). `reads` changes when a turn ends: the shell gets the file again, and shows it again only if it changed |

A `textAppended` adds its text to `markdown` **and** to the last part, if that is `markdown`.

**`FileRef`** is `{ id, name, mimeType, kind: "image" | "file", sizeBytes, image, opens, gone }`, for
his files and a bot's. No path and no address is ever in it. `image` is `{ id, width, height }` or
null (see "Pictures"): there is one for a PNG, JPEG, GIF or WebP of 8 MiB at most, whose head says
its size. `sizeBytes` is null until the gateway has said it. `gone` has the words for a file that
cannot be had.

- **What is a file:** `MEDIA:` with an absolute path or one under `~/`, the line
  `::preview{file="…"}`, and a Markdown link or picture whose address is such a path or
  `file:///…` and ends in an ending that files have (its words stay in the sentence):
  `[settings](/settings)` is a route of a web app, and stays text. Not in code and not in a quotation. What does not
  read as one stays as text. While a reply streams, no half path shows.
- **Hints for another app:** `[[audio_as_voice]]` and `[[as_document]]` are in no words and no
  part, also not by halves while a reply streams. In code they stay.
- **Formulas:** see `docs/decisions/media-play.md` for the rule. In a `markdown` part a formula in
  a line is inline code whose text begins with U+E000, and a formula on lines of its own is a fenced
  block of the language `math`. The item's text keeps the formula as the bot wrote it, so a reply
  with a formula has parts even without a file. A shell that shows a reply at its pace never cuts
  inside such code.
- **When it is asked for:** only for a conversation that is open, once. The gateway says the size
  (`GET /api/fs/stat`) and gives a picture (`GET /api/fs/read-data-url`), each with the `profile`
  of the bot. 404 and 403 are `gone`. Any other failure is asked again with the next reading.
- **A picture of the web** (`https` only, `![…](…)` on a line of its own or in a sentence) is asked for
  by `showPicture`, by the core and not through the gateway. It follows at most 5 redirects, all
  `https`, sends no cookie, credential or referrer, and takes 8 MiB at most, and only a picture.
  The hosts `fal.media` and `fal.run` are read at once, through the gateway
  (`GET /api/media/proxy`). `storage.googleapis.com` is not one of them: anyone can have a bucket.

**What a shell does to open or save a file**

- It names the item and the file. **A path or an address never comes from the page.**
- `getFile` writes to a path of the shell's own (`GET /api/fs/download`). It creates the file and
  refuses to write over one. When it fails or is stopped nothing is left there.
- It opens a file only when `opens` is true. Any other one may be a program, and is only saved.
- `nameToKeep(name)` gives the name on disk: no folder, no leading dot, 240 bytes at most. Saved,
  it never takes the place of a file: "report (1).pdf". In Rust, `keep::Kept` and `keep::put` do
  both.
- What it opened is in a folder of the app's cache, which it empties at its start.
- **A video or a sound that plays** is got once into that folder, as any file. Mac: the command
  `media_file` gives the page an address of the app's own protocol, `media://localhost/<token>`
  (WebView2: `http://media.localhost/<token>`), with a random token that names no path; the
  protocol answers `Range` requests, at most 1 MiB each (`keep::Played`, `keep::piece_of`). The dev
  bridge does the same with `mediaFile`, whose result is `{url}` on a second local port. Phone:
  `MediaPlayer` plays the file.
- **Mac:** the commands `open_file` and `save_file` mark each file with `com.apple.quarantine`. A
  file that cannot be marked is not handed over.
- **Phone:** another app gets the right to read that one file, through the `FileProvider`. Photos
  and Downloads are written through the `MediaStore`, without a permission.

**A bot's HTML** (see `docs/decisions/html-widgets.md`).

- **A page** that the bot opened with `desktop_preview` (`action: "open"`) is an item `page { page: { label, kind } }`, with
  the id `p:<call>`, where the bot called it: live by `tool.start` of that name or of `tool_call`,
  from history by the tool row of either, `calls[].arguments` for the bridge. One item a page a turn.
  `kind` is `html { file }`, `file { file }`, `web { address }` or `local { address }` (`localhost`,
  `127.*`, `::1`, `0.0.0.0`). Its file is got as any file of the item. The step stays in the steps.
- **`widgetSend(conversationId, itemId, text)`** asks the bot what a widget of that reply asks: a
  `prompt.submit` with `display_kind: "hidden"`, in a turn that shows no bubble. Refused with the
  words of why when the item has no widget, the text is empty or over 500 characters, one came less
  than a second before, or the chat is not idle (a turn, a request, a queue, a held message). The
  gateway does not run hidden text as a command. From history a hidden turn is an assistant row after
  the last assistant row of a turn with a gap in the row ids, where its user row was; its reply has
  the id `a:h:<row>` there and `a:h:<submission>` in the client that asked.
- **`lockedPage(html, theme, allowed)`** gives `{ html, policy, permissions }`: the page with a head
  that sets the theme, `hermes.send`, `data-hermes-send` and the door, and the values of the
  `Content-Security-Policy` and `Permissions-Policy` headers to serve it with. Nothing loads but the
  `https` addresses of the hosts in `allowed` (`isHost` says which may be). The shell serves it at an
  origin of its own, and reads its door: `{ortzi:"size",height}`, `{ortzi:"send",id,text}` (answer
  `{ortzi:"sent",id,ok,error}`), `{ortzi:"blocked",host,secure}`, and in a frame of the Mac
  `{ortzi:"link",href}`. In Rust, `keep::Widgets` gets the file anew, at most 2 MiB, and names the
  locked page by a random token, with a digest of the file.
- **Mac:** the command `widget_page` (the item's file, `theme`, `allowed`) gives `{url, digest}`, an
  address of the app's protocol `widget://localhost/<token>` (WebView2
  `http://widget.localhost/<token>`), served with both headers. The window's content policy gains
  only `frame-src widget: http://widget.localhost`. **Phone:** the web view answers its own origin
  `https://widget.ortzi.invalid` with the page and both headers.

## Pictures

No roster, snapshot or patch holds the content of a picture. It holds an id, and the shell asks
for the content once: `picture(id)` gives `{ mimeType, bytes }`.

- **The id says the content** (its SHA-256). The same picture in two chats, or of two bots, has one
  id; another picture has another. What a shell keeps by an id is never wrong, so it may keep it as
  long as it likes, also past a new core. It bounds that cache by bytes, and reads again what it
  let go.
- **The size** is `width` and `height` in pixels as the picture is drawn: the turn that the EXIF of
  a photo asks for is applied. The shell holds the place with it before the content is there. An
  avatar has no size: its place is the face.
- **The core holds the avatars, and 32 MiB of the pictures of messages.** The ones that nobody asked
  for the longest go first. `picture` of an id that an open conversation shows and the core does
  not hold is `notFound`, and has it read again: the item comes again when it is there. A shell
  then asks again. It does the same when the row or the roster comes again.
- **Call it off the thread that draws:** it copies megabytes. It waits for no gateway.
- **Over JSON** the answer is a `data:` URL. Kotlin gets the bytes.

## Effort and the model list

- `Effort` has every level that a client of the gateway can set, from least to most: `none`
  (thinking turned off), `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, `ultra` and
  `persistent`.
- `ModelList.efforts` is every level, in order. `ModelOption.efforts` is what that model offers, in
  order; empty when the model has no effort setting. When the gateway says nothing about a model,
  it is every level.
- `ModelGroup` is one provider route of the gateway: `id` is stable, `provider` is the name to
  show, and two groups can have the same name.
- `setEffort` and `createSession` refuse a level that the model does not offer, with a reason such
  as `plain has no effort setting`. `createSession` with a model that has no effort setting ignores
  the effort.
- **A choice that was not taken is said in `composer.refused`**: one sentence, `The gateway refused
  the model <name>: <reason>.` (or `level <label>`), or `The model was not changed.` (or `The level
  was not changed.`) when no answer came. It is about a choice that the intent had already accepted;
  a call that is turned down at once gives `refused` as before. It comes with the conversation's
  patch and stays until his next `setModel` or `setEffort` in that conversation, or the next message
  that he sends there. When two choices fail in a row it keeps the first.
- **A message does not overtake a pick.** `send`, `queue`, `editQueued` and `removeQueued` that
  follow a change of the model or effort wait until the gateway has answered the change.
- **A guarded change is asked, not taken:** `composer.confirm` is `{ text, modelId, effort }`, the
  gateway's own sentence on a price or terms, and null without a question. The conversation keeps
  running what it ran. `confirmModel` sends the change again with the gateway's token, which stays
  in the core; then the rules of any change hold, and the gateway may ask again. The question goes
  with his yes, his next pick, or a message that he sends without one. Ortzi never says yes itself.
  For a pick made during a turn the gateway asks when the turn is over; the core then does not send
  the pick again. A yes given while a turn runs is asked again after it, in the same words.
- **A turn that ran on another model than the session holds** is said in `composer.fallback`, and
  `composer.modelId` is the model that ran. Live, from the gateway's notice: `<held> could not
  respond (<reason>). <ran> answered.` (`is answering` while the turn runs). Later, from the
  listing, which has no reason: `<ran> answered in place of <held>.` It goes when a turn runs on the
  held model, and with `setModel` or `confirmModel`. Picking the held model sends nothing while the
  line is there.

## The models that he keeps

The list that he keeps and the effort that each model remembers are per device: the gateway has no
place for them. A shell stores `ModelPrefs` as it gets it, gives it back with `setModelPrefs` at
start, and never edits it.

- `ModelPrefs` is `{ kept: string[] | null, efforts: { [modelId]: Effort } }`. `kept` is null until
  he edits the list. `modelPrefsChanged` carries the whole value each time it changes.
- `models` without a query: `groups` holds the models that he keeps and the model in use (that of
  the `conversationId`, or `inUse` for a draft), in the gateway's order. A group with no model is
  left out. With `all: true` it holds every model that the gateway offers this bot, for "Edit list".
  With a query, `groups` holds those of every one of them, kept or not, that match, whatever `all`
  is. The providers have the same order with and without a query.
- `ModelOption.kept` says whether the model is on the list. `lastEffort` is the effort that he last
  used with it, null when there is none or the model does not offer that level any more.
  `startEffort` is what a new session with it starts with: `lastEffort`, else the usual one; null
  when the model has no effort setting.
- While `kept` is null the core makes the list: the models that he used on the gateway in the last
  90 days, and the model of the conversation; when the gateway knows of no use, the first three of
  each provider. The first `keepModel` turns that list into his own.
- `setModel` also sets the conversation's effort: the remembered one of the new model; else the
  present one, if the model offers it; else the offered level that is the fewest steps of the scale
  away, the lower of two as near. A model without an effort setting changes no effort.
- **What is remembered is what ran.** A level is remembered when the gateway has taken it, for the
  model that runs then: after a pick that the gateway takes to another id, for that id and not for
  the row that he pressed. A refused level leaves what was remembered before. During a turn, when
  the gateway holds a pick back, a level is remembered only if it was for the model that still runs.
- `createSession` with a `modelId` and an `effort` remembers that level for that model, as
  `setEffort` does: a draft is where he often chooses. Without an `effort` it uses the remembered
  effort of its model. A draft's `composer.effort` is that model's `startEffort`.

## Approvals

`composer.approvals` is the selector: `{ title, current, rows }`, a row being `{ choice, label,
detail, disabled }`. A shell draws the rows and sends the choice of one with `setApproval`; it holds
no rule of its own.

- It is null until the gateway said how the bot and the chat are set. A shell then shows no value.
  In a session or a bot chat that is opened it is null again from the first snapshot until the
  switch is read again, so what was read before is not shown as read now.
- In a bot chat the rows are `manual`, `smart` and `off`, and set the mode of the bot, which every
  chat of the bot follows. In a session and its draft they are `ask` and `off`, and set the switch
  of that chat. A bot set to `off` disables `ask`, with the reason in `detail`; `off` is in use then,
  and picking it sets no switch, so the chat asks again when the bot does.
- In a bot chat whose own switch is on, `current` is `off`, and any pick turns the switch off.
- `createSession` with `approval: "off"` turns the switch of the new session on before its first
  message. When that fails, the message still goes and `composer.refused` says so.
- A message does not overtake a change. A change that fails reads the value back and says why in
  `composer.refused`.
- On a gateway the mode is `config.get` and `config.set` of `approvals.mode` with the `profile`, and
  the switch is `yolo` with the `session_id` and no `scope` (`scope: "global"` would write the mode).
  The switch is read each time a conversation is opened and after each reconnect: after a restart
  of the gateway, `session.info` and `session.resume` say `yolo: false` while the chat still runs
  without asking. No event tells a second device of a changed switch; it shows there when the chat
  is opened again.

## Applying a patch

1. A `conversation` snapshot replaces whatever you hold for that id.
2. For a patch: ignore it if you hold no snapshot for its `conversationId`, or if its `revision`
   is not above yours. If it is more than one above yours you missed one: call
   `openConversation` again.
3. Apply `change` and take the patch's revision:

| `change.type` | Do |
|---|---|
| `itemAdded` | append `item` |
| `itemsInserted` | put `items`, in order, before the item `beforeItemId`; `null` means at the end |
| `textAppended` | append `text` to the `markdown` of the reply `itemId` |
| `itemReplaced` | replace the item with the same id |
| `olderChanged` | replace `hasOlder` |
| `titleChanged` | replace `title` |
| `tasksChanged` | replace `tasks` |
| `cameChanged` | replace `came`: the rows that came live since he opened it, named before they come |
| `statusSaid` | replace `text`, `command` and `openText` of `status` |
| `stepsChanged` | for each of `steps`: replace the step of `status` with the same id, else append it |
| `statusChanged`, `queueChanged`, `requestChanged`, `composerChanged`, `archiveChanged` | replace that field |

`came` names the rows that came while the conversation is open: his message sent from this device
(a steer too), the receipt of his answer here and the "Worked" or "Failed" line of a turn that ends.
They move in as they come; every other row, and all of an opening snapshot, is history and stands still. A shell moves a row once, the
first time it draws it.

A patch never removes or moves an item: when that happens, a new `conversation` snapshot comes
instead (rule 1). `itemsInserted` can add above what is shown: keep what he is reading where it is.
The status line goes below the last item. A roster carries its own `revision`: keep the highest.

The roster's `bots` come in the order to draw: the pinned ones (`BotRow.pinned`) in the order of
`setPinnedBots`, then the others by their latest activity (their bot chat or any of their
sessions), newest first. A bot that needs him does not move up: `needsYou` shows it. `projects`
holds every project of the bot, also one with no session (`count` 0).

`shortList` is what an open bot shows on the phone's home, as groups ready to draw (`projectId`,
`name`, `sessions`): every session that needs him, works or is unread, and the latest five of the
others with activity in the last 24 hours. The group with the strongest session is first (started
here, needs him, working, unread, then the latest activity), and the rows of a group have the same
order. A project with nothing to show has no group. `sessions.total` counts every session of the
bot that is not archived. An idle session that becomes a day old leaves with the next roster: no
timer runs for it.

`Conversation::apply` in `core/src/patch.rs` is this in Rust.

While a request waits, `status` is null and `composer.turnRunning` stays true: the turn does run.
A shell looks at `request` before `turnRunning`, and shows neither "Steer" nor Stop next to the
card. The status line returns when the request is answered or settled.

`request` has one of six types:

| `type` | What it is | Answered with |
| --- | --- | --- |
| `approval` | `command` is what he allows, in lines. `choices` are the decisions that the gateway takes, in the order to draw | `answerApproval` |
| `question` | `choices` may be empty. With `multiSelect` he can pick several. `step` is its place among questions that belong together | `answerQuestion`, `answerChoices` or `send` |
| `secret` | `kind` is `key`, `sudo`, `unlock` or `code`. `detail` is what it is for, as code. `detail` and `prompt` may be empty | `answerSecret` or `skipRequest` |
| `login` | a name and a password to save for `site` | `answerLogin` or `skipRequest` |
| `connection` | an MCP tool server step (`manage_connections`): `target` in mono, `detail`, `fields` (`name`, `required`, `secret`, `default`), `action`, `phase` (`pending`, `connecting`, `failed`), `attempt` (increments on retry so fields reset) and `step` | `answerConnection` or `skipRequest` |
| `unsupported` | something that Ortzi cannot show. Another client can answer it | nothing |

**A value that he types** for a `secret`, a `login` or a `connection` goes into the call and nowhere
else. A shell keeps it in the field, not in a draft or in saved state, and does not log the call.
The bridge does not repeat it in an error. When the gateway did not take an answer, the same request
comes back. For a `connection`, the card moves to `connecting` until `connection.update` settles it
(leaving a receipt with no typed value) or returns it to `failed` with `attempt` incremented.

A bot's `name` is the one the official apps show: the title of the bot, else the display name of its
profile, else `Hermes` for the `default` profile and the profile's name with capitals for another.

## Steps

`status.steps` is what the running turn did and does, the oldest first. When the turn is over, an
item of the type `worked` has them, with its `line` ready to draw. It stands over the last reply when
that came after the last step, else at the end of the turn. A turn without steps has no such item.

- `status.text` is what the line says closed, as code when `command` is true, and `openText` what it
  says while the steps are open over it. With no `steps` there is nothing to open.
- A step says `line`, as code when `command` is true. `text` is the whole command, path or query;
  without it, `line` is all of it. `textCut` is true when `text` is only the first 2,000 characters.
- The time of a step is `endedMs - startedMs`, or counts from `startedMs` while there is no
  `endedMs`. Without `startedMs` nothing says how long it took: draw no time. A step under one second
  has no time either.
- `failed` is what this device saw. The gateway stores neither a failure nor how long a step took,
  so a turn that it did not see has none.
- The ids of the steps are the same in `status` and in the item, so what he has open can go over
  from one to the other. A step keeps its id when an older page puts others before it.
- When the item comes, a shell hides the status line of the same turn at once: `status` becomes null
  a patch later.

## Tasks

`Conversation.tasks` is what runs for the chat now: background processes and sub-agents, the
oldest first, empty when nothing runs. A `title` is one line of at most 80 characters.

`detail` is the whole text behind it: the command of a process or the goal of a sub-agent, line
breaks kept. A shell shows it when the row is opened.

- The gateway lists only the first 200 characters of a command. The core takes the rest from the
  `terminal` calls that it knows of that conversation: the tool rows of the transcript and the
  `tool.start` and `tool.complete` events. The process id that a call ended with decides; else the
  one known command with that start. With two of them it does not guess.
- `detailCut` is true when the rest is not known: `detail` is then the start, ending in `…`.
- The core asks the gateway nothing more for it, and reads no older page. A command whose call is
  in an older page stays cut until that page is loaded. A sub-agent's commands are not in the
  conversation's transcript.
- A task can gain its `detail` after it first shows: `tasksChanged` brings it.

- `stopTask` waits for the gateway: call it off the thread that draws. It returns when the gateway
  has taken the order. The task leaves `tasks` through `tasksChanged` when it has ended. A task
  that is not there any more has ended, and the call succeeds.
- A shell offers to stop a task only when its `canStop` is true. A process always can. A sub-agent
  can until the gateway has refused once, with `This sub-agent cannot be stopped from here`; then
  its `canStop` is false. Any other refusal is `The gateway did not stop it`.

## Subagents in the transcript

An item `{ "type": "subagents", "line", "tookMs", "subagents" }` holds the subagents that the bot
started in one place: with one call, or with several and no message between them.

- Each has `id`, `goal` (one line), `task` (all of it), `state`, `startedMs`, `endedMs` and `found`.
  `state` is `running` (it may wait for its turn), `finished`, `failed`, `stopped` or `ended`: it is
  over and nothing says how. `endedMs` is null while it runs and when it is `ended`.
- `found` is Markdown, without the lines of the gateway's own. For a failure it is the reason, an
  empty line and what it had found until then. It is null when nothing was told.
- `line` is what stands over the rows, such as `2 of 3 subagents running`; null for one alone.
  `tookMs` is how long all of them took, set once none runs. A shell writes the times.
- The item keeps its place and its `id`, and every subagent its own, live, after a reconnect and
  from history. Each change is an `itemReplaced`.
- It is no message: it is never a preview, never unread and never `firstNewItemId`.
- `tasks` still lists the ones that run, and `stopTask` stops them.
- While subagents run and no turn does, the mark of the chat is `working`, `status` is null and
  `turnRunning` is false. `archive` refuses it as it does during a turn.

## The finder

- The query is split into terms on spaces. **Every term has to match, in any order**, as a chain of
  word starts in order (`relno` matches `Release notes`, `mcp` matches `Model Context Protocol`) or
  as a plain substring. Words end at spaces, punctuation, camelCase and between letters and digits.
  Accents and case do not count.
- Longer pieces rank above shorter ones, neighbouring words above distant ones, early words above
  late ones and a whole word above a part. A piece away from the one before needs two letters.
  That score orders `places` and the commands. `models` is as before.
- **Bot chats, sessions and `more` are ordered by where they match, then by the latest activity,
  then by that score.** First the rows with every term in the title at the start of a word, then
  those with every term in the title, then those that need the place or the preview.
- **Without a query `recent` holds the five chats that were active last,** sessions and bot chats
  of all bots together, the latest first, none archived; a bot chat with no activity is not one.
  `botChats` holds the other bot chats, so that none shows twice, and `sessions` is empty. A shell
  draws `recent` first.
- A shell gives its own commands as `commands: { id, label, words? }[]`, where `words` are more
  words to match on. The result's `commands` holds the ids that match, the best first. Without a
  query it is empty.
- The cases are in `core/tests/core/finder_cases.json`.

## What was said

**The group of the finder**
- Call `searchMessages` with each text of the finder, and with `""` when it closes. It returns at
  once. The core waits for a pause of 200 ms in the calls, asks from three letters on, and drops
  what answers an older query.
- `messagesFound` is `{ query, rows, done }`, whole each time. **Show the rows only while `query`
  is the one on screen** (without the spaces around it). "Nothing matches" needs `done`. Below three
  letters, and on a gateway that cannot search, `done` comes with no rows.
- A row is one chat: `title`, `path`, `face`, `timeMs` of its last activity, and the words in three
  parts of one line, `before`, `hit` and `after`. `his` asks for "You: " before them. `reason` is
  "Archived", or `null`. The core has left out the chats that `search` gives for the query.
- The rows can come twice: first what the gateway's answer settles, then with the chats whose best
  match was a tool's output, after the core has read their newest messages. Keep the highlight on
  its row by its id, not by its index.
- To open a row: `openConversation`, then `findOlder(conversationId, row.words)`. `words` are
  those of his words that were said there.

**In a chat**
- A message matches when what it shows holds every word of the text, anywhere in it. Case and
  accents do not count. Messages of his, replies and messages from another bot count; the last are
  folded, so a shell opens the row when it goes to one. Receipts, what a command printed and
  subagents do not count.
- `findOlder` gives the newest match older than `beyond` (without it, the newest of all), and asks
  for page after page until there is one. `null`: there is none, or nothing older can be had now.
  Closing the conversation, another `findOlder`, or `findInChat` with another text ends the wait.
  The answer can come before the patch with its row.
- `findMarks` takes the texts as the shell has drawn them, so a mark fits the letters on screen.

## Skills by "/"

- `slash(text, conversationId?, botId?)` answers `{ rows, loading, waits }`: what the composer lists
  for this text, in a conversation or in a draft of a bot. All matching and order is in the core. A
  shell calls it for each text that starts with "/", and draws the rows as they come.
- A row is `{ name, about, from, to }`: the name without the slash, what the skill does in one line,
  and the part of the name that matched, in UTF-16 units (`0, 0` when none did). Completed, the text
  is `/name `.
- No rows means no list. There are rows only for a "/" at the start and a name in the making.
- `loading`: the catalog is not here yet. The shell shows nothing and no error. A new roster
  revision tells it to ask again, also after `skills.changed` and a reconnect. A gateway without
  `commands.catalog` has no rows and is not asked at each key.
- `waits`: the text starts with a skill or a command. While a turn runs, `send` queues it and does
  not steer, and the composer says so before he sends. A shell applies the turn itself.
- An item `{ "type": "ran", "command", "line", "markdown" }` is a command that the gateway answered
  by itself. A shell shows one quiet line, `command` and `line`, that opens to `markdown`. It is no
  message of his and no reply.
- A `/compress` is a `ran` item from the start, with `line` and `markdown` empty until the answer: a
  press opens nothing. While it runs, `composer.waits` is true: a steer would be lost, so `send`
  queues. Automatic compaction does not set it. In both, `status.text` is "Compressing the chat".
- A `/plan` and a `/learn` are his message and the bot's reply. The row stores the gateway's own
  prompt, and the core gives back what he typed.

## Silent replies

The gateway has words that mean "nothing to say", `[SILENT]` among them
(`core/src/gateway/silent.rs`). A reply that is one, or begins or ends with a line that is one, is
no message: the transcript has a `receipt` with `Stayed silent` in its place, and it is no preview,
no unread mark and no `peer` item. While a reply streams, a line that may still become the marker is
held back. A message that names the marker inside a sentence shows as it is.

## Messages between bots

- An item `{ "type": "peer", "from", "markdown" }` is a message that another bot sent to this one.
  `from` is that bot's display name. A shell shows one quiet line that opens to the message.
- `reply` has `to`: the display name of the bot that this reply answers, else `null`. As the
  official app does: only the first reply after that message has it, and not when this bot had
  asked that one since he last wrote, so that the message is its answer.
- What a bot answers to a message of this one is a `peer` item too, and never a receipt of a
  background process. Without an answer a `receipt` says `No reply from <name>`. The sending
  itself shows as nothing.
- A `peer` item is not a message of his, is never the preview on home, and never is
  `firstNewItemId`. The reply that answers it is, as any reply.

## A rename

- `renameSession` waits for the gateway, at most four seconds. The new name then comes as
  `titleChanged` and in the roster. A rename on another device comes the same way when the gateway
  tells of it.
- It is `refused` for a bot chat, an empty name, a name of more than 100 characters, while offline,
  and when the gateway does not take the name. The gateway gives no reason for that last one;
  another session with the same name is the usual cause.

## A pinned session

- The pin is the session's own `pinned` flag on the gateway, so every client shows the same pins,
  and Hermes leaves a pinned session out of its automatic archive.
- `SessionRow` and `Conversation` have `pin`: `pinned`, and whether the pin can be changed
  (`allowed`). It is not allowed for a bot chat, an archived session, and with a gateway that
  names no pins. A change of it comes as `pinChanged`.
- `Roster.pinned` lists the pinned sessions of all bots that are not archived, latest activity
  first: `botId`, `face` and the session's row. The session is in its project too.
- `setSessionPinned` shows at once and waits for the gateway, at most eight seconds. When the
  gateway refuses, the pin is as before and the call is `refused` with the reason.
- An archived session opens like any other, and stays archived until `restore`. Input is
  `refused` with "Restore it first".

## A long conversation

- An opened conversation starts with the items of its newest 200 rows (a row is a message or a
  tool call). On a gateway those of the newest 40 show first, as the opening snapshot, and the
  rest follow as one `itemsInserted` above them. A shell that already holds the empty snapshot
  gets the first ones as an `itemsInserted` too.
- `hasOlder` is true while `loadOlder` can bring rows above the first item.
- `loadOlder(id)` adds up to 200 rows above, as one `itemsInserted`. Call it when he scrolls near
  the first item. It returns at once. With nothing older, or while one such read runs, it does
  nothing; after a failed read the next call asks again.
- A conversation that was opened before shows at once with all it holds, and only its end is read.
- The fixture's long conversation opens with its newest 40 items, and `loadOlder` brings 100 more.
- The fixture's `s_mer378` has two tasks; one ends a few seconds after it opens. Its bot `orbit`
  has a project with no session. The bot `juno` has two of them, and six idle sessions of the last
  day.

## The quota

`Roster.quota` is what is used of the quota of each AI provider, as blocks in display order. The
core always sends it; its type is optional as that of `connection`, and none means no block. An
empty list draws no meter. A change of it is a new roster.

- `QuotaBlock` is one login of one provider. `account` is null when the provider has one block.
  `used` is the percent used of its tightest limit, for the meter, and null without a reading.
- `state` is `live`, `old` with the time of the reading (`readMs`), `reading` (the first read is on
  its way) or `none`.
- `note` is what the gateway says of a login with no numbers, such as "Limited". When `noteUntilMs`
  is set the shell writes the time after it: "Limited until 15:30".
- `QuotaLimit` has its `name`, `used` in whole percent, `strokes` (how many of 20 are on), `low`,
  `out` and `resetsMs`, null when the gateway names no reset. A shell computes none of them.
- `refreshQuota()` returns at once and may be called often: the core asks at most every two minutes.
  It also asks by itself on a new connection, on `wake` and when a turn ends. It has no timer that
  asks the gateway.
- **Each ask can make the gateway ask the real provider.** After the first round the core asks only
  the fewest bots that cover the blocks, one at a time.

## On a gateway

- `Roster.connection` is `connecting`, `online`, `returning` or `offline`, with a short message
  that can be shown. The fixture is always `online`. The roster is empty until the first `online`,
  unless one was kept. The core always sends the field; its type is optional so that a roster built by a shell, in a
  test, needs none. None means `online`.
  - `online`: the gateway answers. The first one of a start comes with the bots, their projects
    and sessions; the marks, the waiting requests and the rows of the bot chats follow a moment
    later, as new rosters. After a loss it comes before the next listing: the roster that was there
    stays, and is brought up to date in one piece.
  - `returning`: the first 3 seconds after a loss, or after a `wake` that finds the core without a
    connection. It has no message. **It is not offline**: what shows stays, the status line and the
    tasks of a running turn too, and every intent is taken. What he does waits in the core, in his
    order, and goes out once when the gateway is back.
  - `offline`: no connection by the end of that time, with the reason. What waited fails then, as
    it does while offline. Before the gateway has listed its bots in this run, `connecting` is said
    instead while no try has failed yet. After that a try that hangs is `offline` with
    "Connection lost".
  - A refused credential is said at once, also in those 3 seconds.
  - What went out before the loss is not sent again: it fails when the loss is known.
- `wake()` makes sure of the connection. Call it when he comes back to the app and when the network
  has changed. It returns at once and may be called often. Without a connection the core tries at
  once and starts its waiting times over. With one it asks the gateway for a sign of life, and
  connects again when none comes within 2 seconds. After a refused credential it does nothing.
- `Roster.connection.retry` says where a press of "Retry" stands, and the core decides it: the shells
  only draw it. `offered`: show the button. `trying`: he pressed it. None: show no button. It is
  offered when `offline`, except after a refused credential and while the gateway asks to wait
  before another sign-in.
- `retryConnection()` tries at once and returns at once. Until the gateway answers, 3 seconds at
  most, `connection` is `returning` with `retry` `trying`, and what he does waits as after a loss. A
  try that fails sooner does not end it sooner. A refused credential does. While `trying` a shell
  keeps the strip, says "Connecting…" without a message, and shows no small sign. It does nothing
  after a refused credential, with a connection, or while a press is on. Offered over the bridge as
  `retryConnection`. The fixture ignores it.
- Without a `wake` the core finds out too: when the clock of the system says that the device slept,
  and when nothing at all came for 10 seconds while an answer was due. An upload that the gateway
  still takes in, and a slow call on a connection that still talks, are no silence.
- A try to connect that hangs does not hold up the next one: in the first 3 seconds one starts
  every 0.8 seconds beside it. The first to get in is the connection and the others are given up.
- A conversation id is the Hermes session id. A bot whose profile has no bot chat yet has one
  with the id `chat:<profile>`; it is empty and a message to it is refused.
- A conversation whose rows are not read yet comes with no items. Its newest messages follow
  first.
- The models are listed after the first `online`. An open conversation gets its model as a patch. A
  `Draft` is not pushed: a roster arrives when the models do, so a shell that shows a draft asks
  `draft(place)` again on each roster.
- A draft from before the models are listed has an empty `modelId`. `createSession` takes that as
  none, and the bot uses its own.
- What a bot is offered is what the model picker of the official app can reach for it, in the
  order of the gateway: the providers that are set up; a fast, large or dated form of a listed
  model is left out, unless it is in use.
- The first list of the models that he keeps comes from `GET /api/analytics/models` of each bot
  over 90 days, asked once per connection with the model options. A model that only did errands,
  such as naming sessions, does not count. A gateway that does not answer has no use.
- `setModel` is one `session.mutate` of the model with its `reasoning`, so a gateway that refuses
  the model keeps the effort too. A pick of the model that runs sends the effort alone.
- The changes of one conversation are sent one after the other, in the order of the intents. The
  conversation shows his last choice until the gateway has answered it: nothing that the gateway
  said before then moves the model or the effort. After that answer it shows what the gateway runs.
  A refused model or effort goes back to what runs, and `composer.refused` gives the gateway's own
  reason.
- **A gateway with a named provider (`providers` or `custom_providers`) cannot take a session back
  to the default endpoint (`model.base_url`) for a model that both offer** (Hermes 1.0.5 and
  1.1.2): it takes `custom`, or no provider, to the named one. `createSession` can start on the
  default endpoint, and a model that only it offers can be picked while on it. After every pick the
  core reads the session, and `composer.modelId` is the model and provider in use, which can differ
  from the row that was pressed.
- `ModelOption.price` is what the gateway says a million tokens cost, or null. The gateway may
  learn prices after the first listing.
- Every intent works. `search` and `places` work on what the core holds.
- Unread and `firstNewItemId` rest on the gateway's read mark, so they survive a restart and are
  the same on every device. The core writes the mark when a conversation is closed, when a turn
  ends in an open one, and for `markRead` and `markUnread`; while offline nothing is written. A
  session that was never marked counts as read by the gateway: for it the core remembers, until it
  stops. `firstNewItemId` is the first reply newer than the mark among the loaded items; a reply
  that he saw begin counts as seen. A chat that is closed before its messages came is read up to
  what the roster listed. A bot chat's mark is asked for after the roster is out, at a
  connect and then only after a new message, a turn that ends or a mark of this device, so its
  unread mark can follow as a roster change.
- A project that the gateway made from a folder shows only with a session in it.
- The gateway announces no end of a process. The core reads the tasks of a chat when it opens,
  when a tool, a turn or a sub-agent ends, and every 5 seconds while an open chat has one. The
  list of a closed chat is brought up to date when it opens. `offline` empties it.
- A reply keeps one id from its first patch until the stored rows replace the live ones.
- A steer splits the reply at once, on the device that sends it. No event names a steer, but the
  gateway stores it while the turn runs, so another device shows it from the stored rows: when it
  opens the chat or comes back to it, and, while it stays on it, when the model is next asked,
  which for a steer during a command is after the command.
- The receipt of an answer shows only on the device that answered: the gateway stores none.
- The end of a background process is a receipt on every device, at the place of the gateway's note:
  `Background process finished`, `Background process failed · exit 255` or
  `Background process ended` (no code). Nothing of the note's text reaches a shell. It is never a
  preview on home and never marks unread. The other notes of the gateway show nothing.
- A message of his, in the transcript, the queue and the preview, is what he typed: blocks that the
  gateway or a memory plugin added are gone, and a context reference such as `` @url:`…` `` is the
  plain address, or the plain name of what it points to. Code stays as written.
- `Face.image`, when set, is the whole face: the id of a picture (see "Pictures"). Else
  `Face.paths`, when not empty: draw exactly these, in order, in a square of 0 to 100. Else `shape`
  in `color`. A picture arrives after the first roster, as a new roster. While it is read, and when
  it cannot be read, the shell draws what the rest of `Face` says. A place that showed another
  picture may keep it until the new one is read, never after the read failed.
- While the connection is down a conversation keeps what it shows. The core connects again by
  itself.
- A refused token, username or password is the exception: the core does not try again. A shell
  that wants another try makes a new core. The message is `The gateway refused the username or the
  password` or `The gateway refused the token`.
- With a password the core keeps what the gateway gives in memory only and signs in again by
  itself. It stores nothing: the shell keeps the username and the password, in the system keychain.
- Without a voice note, `createSession` is the one intent besides `renameSession` that waits for
  the gateway: the gateway chooses the id. It waits as long as the core gives any call, the one
  that starts a turn among them: about 30 seconds. **Call it off the thread that draws.** An id
  means that the session is there and the message is on its way; if the gateway then does not take
  the message, the transcript says that it was not sent. `refused` means that nothing was sent.
- `OrtziCore::wait_online` and `wait_loaded` block until the whole roster, or a conversation's
  rows, are there, or until the gateway is said to be offline. They are for a caller that asks
  once, like the CLI. A shell uses the listener.

### A pause

A shell calls `pause()` when the app leaves the front for good (a phone app in the background, a
hidden or minimized window, not one that only lost the focus) and `resume()` when it is back.
Both return at once. The fixture ignores them.

- Paused, the core makes no call of its own: no timer runs, and no event starts a status read, a
  listing, a reading of tasks, sub-agents, quota or models, or a read mark. A link that is lost is
  not dialed again, and `wake()` does nothing.
- What he asks for still goes out, and what is under way, an upload or a send, finishes. An intent
  without a connection connects for it and waits as in any other gap.
- The events of the attached conversations still apply, so what shows is not stale by what they
  say, and a request from one of them shows.
- A link that is lost while paused leaves the connection `returning`, with no end until he asks for
  something or comes back.
- `resume()` makes sure of the connection as `wake()` does, reads the roster once, at once, and
  reads what the events of the pause left unread. Without a `pause()` before it, it is a `wake()`.

## The kept roster

A shell that gives a private folder of the app to `gateway` or `gatewayWithPassword` gets the list
of the last run at once. The fixture keeps nothing.

- The first roster then holds the kept bots, projects and conversations, with `returning`. It is
  the gap of a return: intents wait, and after 3 seconds it is `offline`, or `connecting` while no
  try has failed. `online` comes with the first listing of this run, not with the greeting, and
  what waited goes out then.
- Nothing in it works or waits: no status, no request, no count of them. Unread marks are as they
  were. `archive` is refused with "Waiting for the gateway" until the gateway has listed the
  session.
- A conversation of it has no items until the gateway answers. While the connection is `offline` a
  shell says that the chat opens when the gateway answers.
- Once the whole first listing is in, the state is as without a kept roster. What the gateway no
  longer has goes then, also a conversation that is open: `openConversation` of it is `notFound`,
  and a shell leaves it.
- The file is `roster.json`, readable by its owner only. It holds the ids and names of bots and
  projects, the faces with the content of their pictures (`picture` gives it before the gateway
  answers), and of each conversation its ids, title, time, unread, pinned and archived, and the
  last line of a bot chat. No message, request, status, task, folder, quota, model or
  credential, and of the address only a hash with the user. It is written when what it holds has
  changed: as soon as the first whole listing of a run is in, then at most every 2 seconds, and
  when the core is dropped. A shell whose process ends without dropping the core calls `finish()`
  first (the Mac app as it quits, and `ortzi send` and `open`), which also waits, 5 seconds at most,
  until what was asked for has had its answer from the gateway. A file that is broken, of another
  version or of another gateway or user is no file.

## The dev bridge

`cargo run -p ortzi-cli -- serve --port 8787` serves one fixture core on
`ws://127.0.0.1:8787`. With `--gateway <url>` it serves a core on that gateway; the token comes
from `ORTZI_TOKEN` or `--token-file <path>`. With `--user <name>` it signs in with a password
instead, which comes from `ORTZI_PASSWORD` or `--password-file <path>`. With `--keep <dir>` the
roster is kept in that folder (see "The kept roster"). The same options work for
`roster --json`, `conversation <id> --json` and `send <id> <text>`, which prints the snapshot and
then each patch as JSON lines until the turn ends.

It refuses a browser whose page is not of this machine (`Origin` other than `localhost`,
`127.0.0.1`, `[::1]` or `tauri.localhost`). All clients share it. A client gets the roster when it connects and after
every change, and snapshots and patches only for the conversations it opened (`createSession`
opens one). A response and the pushes it caused are not ordered against each other.

The bridge has calls of its own for a page, in place of the commands of the desktop app:
`openFile` and `saveFile`, with the conversation, the item and the file. Nothing opens: both put
the file in the folder of `serve --files <folder>`, or in one among the temporary ones.
`mediaFile` gives `{url}` of a file that plays, and `widgetPage` (with `theme` and `allowed`) gives
`{url, digest}` of a bot's locked HTML, both on a second local port.

The method names and parameters are the table above (`core/bindings/ts/Call.ts`). The pushes are
`core/bindings/ts/Push.ts`. A Tauri shell can use the same two types from the crate
(`ortzi_core::bridge::Call` and `ortzi_core::Push`).

One example of each message, long ones cut with `…`:

```
request   {"id":2,"method":"send","params":{"conversationId":"s_mer378","text":"Use a feature flag"}}
result    {"id":2,"result":null}
error     {"id":4,"error":{"type":"refused","reason":"A bot chat stays"}}
roster    {"event":"roster","payload":{"revision":0,"needsYou":[{"conversationId":"c_juno","botId":"juno", …
snapshot  {"event":"conversation","payload":{"id":"s_mer378","revision":0,"kind":"session","botId":"orbit", …
patch     {"event":"patch","payload":{"conversationId":"s_mer378","revision":5,"change":{"type":"textAppended","itemId":"i21","text":"I "}}}
```

## What the fixture does

It holds the sample content of `docs/mocks/r3/shared/data.js`, with times counted back from the
moment it starts. Nothing is kept: a restart gives the same content again.

- `s_mer378`, `s_ortzi_audit` and `c_sentinel` run until you do something to them. `s_mer378`
  has a queued message.
- `s_mer377` waits for an approval and `c_juno` for an answer to a question. Their turns run, so
  they show no status line until you answer.
- The steps of the running turns: `s_mer378` runs a command after six steps, one of them failed,
  `c_sentinel` does three things at once, and `s_ortzi_audit` runs a command of many lines.
  `s_harbor_bug` holds a turn that is over, with nine steps, one of them failed.
- A message `work` to an idle conversation starts a turn of eight steps of every kind, one of them
  failed, with a message in between and three at once; it takes about 11 seconds. `work 60` starts
  one of 60 short steps.
- `c_orbit` and `s_ortzi_stack` are unread.
- `s_mer378` has two tasks: a process with a long command of several lines, which cannot be stopped
  and ends by itself, and a sub-agent that runs until `stopTask` ends it, after a moment.
- `s_cron` ends with a silent turn.
- `s_backup` has three subagents and no turn. Once it is open one finishes after 4 seconds, one
  fails after 8 and the last finishes after 12; then the bot answers. `s_mer357` holds a group that
  is over (finished, stopped, ended) and `s_keys` a single one.
- The quota has a block for every state: live, low, out, two accounts, old, limited, none, reading.
- A message to an idle conversation starts a turn: a status line, then a reply in word chunks,
  then the turn ends. A steer closes the reply and a new one follows it.
- Every scripted reply is the same sample text.
- Approvals: the bot `juno` is set to `manual`, `ledger` to `off`, the others to `smart`; the
  switch of every chat is off.
- Every voice note is "transcribed" to `This is a sample voice note from the fixture backend.`
- A message with attachments shows its files at once. A message of his in `s_ortzi_stack` has one
  picture and one file, and one in `s_keys` a photo that its EXIF turns. The bot Vesta has a
  picture as its face.
- The model list has three groups. `OpenRouter` is long, and some models offer every level, some
  three, `GPT-5.6 Tera` two (`low`, `high`) and some, such as `Gemma 4 27B`, none. The bot
  `sentinel` is offered the Anthropic and OpenAI groups only.
- Until he edits it, the list is `Opus 5.6`, `Fable 5.2`, `GPT-6.2 Sol`, `GPT-5.6 Tera` and
  `Gemma 4 27B`; `Sonnet 5.6` is not on it. `Fable 5.2` remembers `xhigh`.
- `s_mer366` has the files and pictures of a bot and one picture of his: a chart, a row of three, a
  PDF, two tables, a script that is only saved, a picture of the web, and `orders-may.csv`, which is
  gone. The first download of `orders-april.csv` breaks off. No address is asked for anything.
- "heron" was said in the archived `s_mer90` and far up in `s_long`: in a message of his, and above
  that in the middle of a reply that is taller than a screen.
- `s_long` (bot `sentinel`, 40 days old) holds 2,000 generated items, to try the speed of a shell.
