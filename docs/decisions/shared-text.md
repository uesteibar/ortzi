# Decisions · shared-text

- **Shared text is held like a shared file, and goes out only when the person sends it.** It waits under the bar on Home and goes into the composer of the next chat or draft that is opened, on a new line after what is there.
- **Only `EXTRA_TEXT` is taken, without the space around it.** The page title in `EXTRA_SUBJECT` is left out.
- **Beside a shared text, a `text/*` share's `clipData` is not attached.** Some apps put a picture for the share sheet there. A file shared as `EXTRA_STREAM` is attached, with its caption.
- **A share from Recents is ignored (`FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY`).** When the activity that a share started is gone and its task is opened again, Android gives the same intent with this flag and with no saved state. Rotation is already covered by the saved state.
- **A new share drops the held one at once,** and a file share that is still being read is not taken afterwards. Discard and disconnect do the same.
- **"1 link" is said only when the whole text is one `http` or `https` address.**
