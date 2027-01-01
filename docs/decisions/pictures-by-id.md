# Decisions · pictures-by-id

No view model carries the content of a picture any more. `docs/seam.md` ("Pictures") has the
contract. Here is why.

**The core**

- **The id is the SHA-256 of the content.** It never stands for other bytes, so a shell may keep
  what it read by it for as long as it likes, and equal pictures are held and read once. The path
  of the gateway would name another picture after a move or a change.
- **The size is read from the head of the file,** with the turn of the EXIF of a JPEG, and nothing
  is decoded. A file that does not say its size is not shown; it keeps its name. Only PNG, JPEG,
  GIF and WebP are pictures now: before, any `data:image/` that the gateway served was passed on.
- **The core holds what a bot or a conversation shows,** and drops it with them. It had no limit of
  its own: an open chat with ten photos of 4 MB held 40 MB. (Changed: `bot-files.md` has the limit.)
- **A chat that is let go drops its pictures too,** and what it knew of the files, so opening it
  asks the gateway again. A file that this device sent then shows as after a restart, from its
  stored path.
- **`picture` takes only the handle under the lock of the core** and copies outside it. Over the
  bridge it is a call that waits, so that the copy is not on the thread of the calls.

**The shells**

- **Mac: 64 MB of `data:` URLs,** by id. What is on the screen is never dropped. A chat picture
  that is not read yet is a clear box of its size.
- **Phone: 32 MB of decoded chat pictures** by id and decoded size, and 8 MB of avatars. Before it
  was 32 bitmaps of any size. 32 MB is a screen of the largest ones several times over; 8 MB is
  more than 50 bots. Two reads or decodes run at a time, so a fling does not decode what it passes.
- **A read that fails is not kept as an answer.** It is asked again when the row or the roster
  comes again.
- **A new avatar takes the place of the old one when it is ready.** When the read fails, the place
  shows the drawn face of its bot, never the picture that was there before: the place may be
  another bot's by now. While that read is still under way, it still shows the picture before.
- **What was just sent stands in** for the stored picture of the same name and size until that is
  read, so the message does not blink.

## Numbers

Core, release build. The time is the median for the publish of one text delta.

| | Before | After |
|---|---|---|
| Roster push, eight avatars of 200 KB | 2,188,352 bytes | 4,144 bytes |
| Snapshot, chat with ten photos of 4 MB | 56,201,643 bytes | 5,287 bytes |
| Publish of a text delta | 3,076 µs | 3 µs |

Phone, emulator, a chat with 20 photos of 12 MP scrolled to the end and back.

| | Before | After |
|---|---|---|
| Peak memory (total PSS) | 1,185 MB | 173 MB |
| Janky frames | 72 % | 7 % |
| Frame time, p50 / p99 | 77 / 400 ms | 20 / 42 ms |
| Longest frame (histogram bucket) | 1,000 ms | 400 ms |
