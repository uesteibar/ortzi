# Decisions · phone-attach

What the paperclip of the phone offers, and what happens to a picture. `docs/design.md`,
"Attached files", says how it behaves.

**Decided by the owner**

- **A menu at the paperclip,** not a sheet: the keyboard stays up. Photos, Camera, Files.
- **The menu stands as the demo draws it,** its lower edge 10 dp over the closed composer, which is
  18 dp over the circle of the paperclip.

**Where `docs/design.md` leaves it open**

- **A picture is converted when it is sent,** not when it is picked. The chip is there at once, no
  converted copy is written to disk, and "Try again" sends the bytes that were made the first time.
  The refusal over 64 MB is of the file as picked.
- **A full message opens nothing.** With 10 files on it, a row says "A message takes at most 10
  files" in the composer's quiet line and starts no picker.
- **A photo of the camera stays in the app's cache** until it is a day old, and goes at the next
  start after that. It is not deleted when it is sent, and a photo just taken survives the death of
  the process.
- **The menu is drawn by the app, not as a popup window,** so the keyboard and the focus of the
  field stay as they are.
- **The focus of TalkBack goes back to the paperclip** when the menu closes. Compose has no call for
  it, so the view is asked to focus the node that carries the paperclip.
- **A transparent picture is found by its pixels.** A PNG with an alpha channel but nothing see-through
  becomes a JPEG when it is over the limit.
