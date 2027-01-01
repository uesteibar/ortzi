# Decisions · one-shot-messages

A one-shot turn (`finite` on `prompt.submit`) sends no `message.interim`: its segment stays 0, its
offset runs on over the whole turn, and a `message.delta` with no text says where a message ends.

- **That delta ends a message where the last delta ended.** Said again in a replay, it ends the
  same message at the same place. A normal turn sends none.
- **A turn keeps its messages by (segment, offset where each starts).** A normal turn has one per
  segment, so it is as before.
- **What was missed comes from the stored rows.** When the gateway no longer holds the events to
  replay (`truncated`, `snapshot_required`), a one-shot turn gets no full text of them. The core
  then takes the saved messages of the turn from the rows, and reads them again when a tool starts.
  A saved message stands for the streamed one that it starts with, one to one and in order. This
  compares text, which rule 1 of the core says not to do: a streamed message has no row id.
- **A turn with a steer or a receipt takes the rows too.** What they hold stays on the side of the
  split where it was said (`steer-keeps-messages.md`).
- **A message whose start was missed shows once it is complete,** as in a normal turn.
