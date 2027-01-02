# The status line while the chat compresses

- **One set of words for both kinds,** from the core: "Compressing the chat". Nothing stays in the
  transcript (the owner picked this).
- **Automatic compaction is told by the gateway:** `status.update` with `compacting` (repeated each
  60 s) and `compacted`. The words stand between the two, over anything else the turn does, and go
  with the turn.
- **A typed `/compress` is told by its text,** unlike other commands ([slash commands](slash-commands.md)):
  the gateway sends no `status.update` for it. `/compress` and `/compact` count, on this device and
  for a prompt that another one sent. A `--preview` or `--dry-run` compresses nothing and does not
  count.
- **The quiet line is there from the start,** so the command is never a bubble of his. It has its
  chevron already, so that the row keeps its shape, and a press opens nothing until there is an answer.
- **What he sends during a `/compress` waits in the queue.** On a 1.1.3 gateway a redirect is
  rejected and a steer is accepted and then dropped, so the message was lost. `composer.waits` says
  so to the shells. During automatic compaction a steer is kept, and nothing changes.

Limits, all of the stock gateway:

- A viewer that opens the chat during a compaction reads no `compacting` until the next repeat, up
  to 60 s.
- Stop does not end a `/compress` on 1.1.3: the gateway runs it to its answer. Ortzi shows the
  turn as stopped, so the words go at once. A message sent then waits at the gateway and runs
  after the compression, and until it does nothing says that it waits.
- The gateway stores neither `/compress` nor its answer, as with other commands.
