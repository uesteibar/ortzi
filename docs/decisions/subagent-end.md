# Decisions · subagent-end

The subagents of a bot show in the chat. `docs/design.md` ("Chat") has the look, `docs/seam.md` the item, `docs/architecture.md` the sources. Here is why.

- **One item for each place, not one for each subagent.** Calls with no message between them share it. A note on a newer page and its call on an older one join when the older page comes.
- **The core gives the words of the line, the shells the times.** A running time counts without a patch.
- **All rows of a call start at the time of the call.** The history holds no other start, and the live rows have to say the same.
- **"Ended" for all that nothing explains:** a task that the gateway refused, a one-shot turn in the history (its call has no result there), a batch that a crash of the gateway cut off, a subagent without last words.
- **`continue` of a finished subagent is a row of its own,** where the bot asked for it. The first row keeps what it found.
- **One that leaves the list without a word stays "running" for about one poll.** Its event is usually on its way. Then its own transcript is asked once.
- **A summary of 500 characters is asked for again.** The event cuts there, and the row should not wait for the note of the whole call to be complete.
- **A reason can come after the failure.** The event of an end does not always have it; the note, a moment later, does.
- **One grey dash for "stopped" and "ended".** The words tell them apart, and neither is a failure.
- **A row that he has open keeps the group open.** Closing that row later does not close the group: rows would leave under his hand. He closes it by its line.
- **The working sign has no status line behind it.** The bot is free: he can write, and the message starts a turn.
- **On the Mac the time of a running row is not in its spoken name.** It would change each second. TalkBack has it, because it reads a row only when he is on it.
- **What a change leaves in place.** At the end of the chat the end stays. Further up the top of the group stays when it is in the view, else what follows it. What he pressed stays under the pointer. The phone's list is anchored at its lower end, so there the chat holds the top of the group for each frame of the 320 ms. On the Mac a message from another bot follows the same rule.
- **The opened text on the phone has the 16 sp of a message from another bot,** not the 15 of the prototype.
- **From a font scale of 1.3 the time on the phone goes under the goal.** Beside it, "Failed · 1m 10s" would leave the goal a few letters.
- **A row shows words of the subagent, and nothing that the gateway wrote for the model.** From Hermes 1.1.3 a note frames those words as a report to verify, and a stopped one without words has a sentence that says not to send it again. The frame goes, and a stopped row shows its own words or nothing. The core knows these texts by how they start, so a new one shows until it is added there. The texts of older gateways stay known.
