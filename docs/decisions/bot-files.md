# Decisions · bot-files

The pictures and files of a bot in the chat. The look is in `docs/design.md` ("Files and pictures in
a message"), the contract in `docs/seam.md` ("Files and pictures of a message"). Here is why.

## The parts

- **The core cuts the text.** One rule, for what streams and what is stored, so a reply does not change
  when it is read again. A shell that looked for `MEDIA:` itself would do it twice, differently.
- **The rule for a path is that of the gateway** (`gateway/platforms/base.py` of 1.1.2), but for its
  look at the disk. A path with spaces ends at an ending that files have.
- **A file in a sentence stands under its paragraph,** and the sentence says its name. While the
  paragraph streams the file does not show yet: it would move with each line.
- **An id is a hash of the path,** cut to 8 bytes. It names the file to the core and says nothing of
  the gateway's machine.

## Pictures in memory

- **32 MiB of them are held, the last ones used.** A shell keeps what it draws, and what it asks for
  again can be read again. Measured with an open chat of 40 pictures of 4 MB, release build: 84 MB for
  the process once all are known, 122 MB after each was asked for again. Without a limit: 200 and
  239 MB.

## The web

- **The phone or the Mac asks the host itself, after "Show".** The gateway's proxy serves only its own
  list of hosts. Asking says to the host that he reads the message, so only he starts it.
- **Two hosts are read at once:** `fal.media` and `fal.run`, which make the bots' pictures. The list of the
  gateway also has `storage.googleapis.com`, where anyone can keep a file: it is left out.
- **No picture in a reply loads by itself,** also not one of raw HTML: the page takes every address out
  of what it draws. Only a picture that is written out in the reply (`data:`) stays.

## Opening

- **The list says what may open, not what may not.** An ending that is not on it, also a new kind of
  program, is only saved. What hides an ending (a line break, a sign that turns the direction of the
  text) is taken out of the name before it is judged or shown.
- **The window names the item and the file.** A page that was taken over cannot open a path.
- **Nothing is kept for the next time.** A second press gets the file again: the bot may have changed it.
- **The mark of a download is put on with `xattr`,** which is on every Mac. No new dependency.
- **Below Android 10 saving is refused with words.** It would need the storage permission.

## The chat does not jump

- **A picture without a size holds 16 by 10.** When the size comes, the list moves by the difference in
  the same frame, if the upper edge of the picture is in sight. With that edge out of sight he sees
  only what is under it, and the list keeps that by itself.

## The viewer of the phone

- **It reads the part that is in sight,** at the size at which it is drawn, 80 ms after the fingers rest.
  A photo of 48 megapixels would take 192 MB whole. A format that Android cannot read in parts is
  read whole, scaled to 8 megapixels at most.
- **It is in the window of the app and not a dialog,** so Back and the bars of the system stay the same.
